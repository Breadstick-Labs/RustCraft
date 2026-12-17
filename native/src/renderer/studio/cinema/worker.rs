//! Keep meshing, readback and disk writes off the egui event thread.
//! The editor queues at most one request, so a scrub cannot queue a movie.
use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
    mpsc,
};

pub(super) enum Request {
    Frame(u32),
    Check,
    Prepare,
    Export(Selection, PathBuf),
    Movie(movie::Destination),
}

#[derive(Clone)]
pub(super) struct Still {
    pub number: u32,
    pub image: image::RgbaImage,
    pub camera: Camera,
    pub digest: String,
}

pub(super) enum Reply {
    Still(Still),
    Progress(u32, u32),
    Prepared,
    Done(String),
    Failed(String),
}

struct Cursor {
    scene: Scene,
    next: u32,
    shot: usize,
}

/// Compressed PNGs and their index live in unnamed temporary files.
struct Prepared(Rows);

impl Prepared {
    fn new(
        state: RenderState,
        art: &Art,
        script: &Script,
        progress: impl FnMut(u32, u32) -> Result<()>,
    ) -> Result<Self> {
        let rows = shoot(
            state,
            art,
            script,
            Selection {
                preview: true,
                ..Default::default()
            },
            progress,
            |_, rgb| {
                let mut png = std::io::Cursor::new(Vec::new());
                rgb.write_to(&mut png, image::ImageFormat::Png)?;
                Ok(png.into_inner())
            },
        )?;
        Ok(Self(rows))
    }

    fn frame(&mut self, number: u32) -> Result<Still> {
        let (row, bytes) = self.0.get(number)?;
        let image =
            image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)?.into_rgba8();
        Ok(Still {
            number,
            image,
            camera: row.camera,
            digest: row.scene_sha256,
        })
    }
}

#[derive(Default)]
pub(super) struct Preview {
    reader: Option<Reader>,
    cache: std::collections::VecDeque<Still>,
    prepared: Option<Prepared>,
}

impl Preview {
    pub(super) fn seek(
        &mut self,
        state: &RenderState,
        art: &Art,
        script: &Script,
        number: u32,
        stop: &AtomicBool,
    ) -> Result<Still> {
        if let Some(i) = self.cache.iter().position(|p| p.number == number) {
            return Ok(self.cache.remove(i).unwrap());
        }
        if let Some(prepared) = &mut self.prepared {
            return prepared.frame(number);
        }
        if self.reader.is_none() {
            let size = Selection {
                preview: true,
                ..Default::default()
            }
            .size(script);
            self.reader = Some(Reader::new(state.clone(), size, art)?);
        }
        self.reader.as_mut().unwrap().seek(script, number, stop)
    }
}

/// Playback and streaming export both visit frames in output order. Replaying
/// from shot-local zero when we wrap keeps the history on both sides of a cut.
pub(super) struct Reader {
    renderer: Renderer,
    cursor: Option<Cursor>,
}

impl Reader {
    pub fn new(state: RenderState, size: [u32; 2], art: &Art) -> Result<Self> {
        Ok(Self {
            renderer: Renderer::new(state, size, art)?,
            cursor: None,
        })
    }

    pub fn seek(&mut self, script: &Script, number: u32, stop: &AtomicBool) -> Result<Still> {
        self.seek_checked(script, number, &mut || -> Result<()> {
            if stop.load(Ordering::Relaxed) {
                return Err(
                    std::io::Error::new(std::io::ErrorKind::Interrupted, "Cancelled").into(),
                );
            }
            Ok(())
        })
    }

    pub fn seek_checked(
        &mut self,
        script: &Script,
        number: u32,
        check: &mut dyn FnMut() -> Result<()>,
    ) -> Result<Still> {
        check()?;
        ensure!(number < script.length, "preview frame outside film");
        let renderer = &mut self.renderer;
        let (index, local) = script.locate(number);
        let shot = &script.shots[index];
        if self
            .cursor
            .as_ref()
            .is_none_or(|c| c.shot != index || c.next > local)
        {
            let scene = Scene::load(shot, check)?;
            renderer.stage(&scene, check)?;
            self.cursor = Some(Cursor {
                scene,
                next: 0,
                shot: index,
            });
        }
        let c = self.cursor.as_mut().unwrap();
        loop {
            check()?;
            let f = c.next;
            let frame = advance(script, shot, &mut c.scene, f, check)?;
            renderer.step(&c.scene, &frame, f == local, check)?;
            c.next += 1;
            if f == local {
                return Ok(Still {
                    number,
                    image: renderer.image(&c.scene, script, shot, &frame, check)?,
                    camera: frame.cameras[0],
                    digest: frame.digest,
                });
            }
        }
    }
}

pub(super) struct Worker {
    pub send: mpsc::Sender<Request>,
    pub replies: mpsc::Receiver<Reply>,
    pub cancel: Arc<AtomicBool>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

impl Worker {
    pub fn new(
        ctx: egui::Context,
        state: RenderState,
        art: Art,
        source: String,
        script: Arc<Script>,
    ) -> Self {
        let (send, requests) = mpsc::channel();
        let (results, replies) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        std::thread::spawn(move || {
            let mut preview = Preview::default();
            for request in requests {
                // Long CPU checks can advance hundreds of thousands of
                // frames per second. Bound UI traffic independently of work.
                let mut sent = std::time::Instant::now();
                let mut last = None;
                let progress = |n, total: u32| -> Result<()> {
                    ensure!(!stop.load(Ordering::Relaxed), "Cancelled");
                    if last != Some(n)
                        && (last.is_none()
                            || n >= total.saturating_sub(1)
                            || sent.elapsed() >= std::time::Duration::from_millis(40))
                    {
                        sent = std::time::Instant::now();
                        last = Some(n);
                        results
                            .send(Reply::Progress(n, total))
                            .map_err(|_| anyhow::anyhow!("Studio closed"))?;
                        ctx.request_repaint();
                    }
                    Ok(())
                };
                let reply = match request {
                    Request::Frame(n) => preview
                        .seek(&state, &art, &script, n, &stop)
                        .map(Reply::Still),
                    Request::Check => check(&script, progress)
                        .map(|_| Reply::Done(format!("Checked {}", frame_count(script.length)))),
                    Request::Prepare => {
                        preview = Preview::default();
                        Prepared::new(state.clone(), &art, &script, progress).map(|take| {
                            preview.prepared = Some(take);
                            Reply::Prepared
                        })
                    }
                    Request::Movie(dest) => {
                        preview.reader = None;
                        dest.record(state.clone(), &art, &script, false, progress)
                            .map(|_| Reply::Done(format!("Saved {}", dest.path.display())))
                    }
                    Request::Export(selection, dir) => {
                        preview.reader = None;
                        record(
                            state.clone(),
                            &art,
                            &source,
                            &script,
                            selection,
                            &dir,
                            progress,
                        )
                        .map(|_| Reply::Done(format!("Saved to {}", dir.display())))
                    }
                };
                let reply = reply.unwrap_or_else(|err| {
                    preview.reader = None;
                    if stop.load(Ordering::Relaxed) {
                        Reply::Done("Cancelled".into())
                    } else {
                        Reply::Failed(format!("{err:#}"))
                    }
                });
                if let Reply::Still(still) = &reply {
                    if preview.cache.len() >= 48 {
                        preview.cache.pop_front();
                    }
                    preview.cache.push_back(still.clone());
                }
                if results.send(reply).is_err() {
                    break;
                }
                ctx.request_repaint();
            }
        });
        Self {
            send,
            replies,
            cancel,
        }
    }
}
