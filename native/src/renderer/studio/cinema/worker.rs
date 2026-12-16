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

/// One unnamed, compressed temporary file keeps long previews out of RAM
/// and guarantees OS cleanup even when the application exits mid-render.
struct Prepared {
    file: fs::File,
    offsets: Vec<(u64, u64)>,
    rows: Vec<Exposure>,
}

impl Prepared {
    fn new(
        state: RenderState,
        pixels: &image::RgbaImage,
        script: &Script,
        progress: impl FnMut(u32, u32) -> Result<()>,
    ) -> Result<Self> {
        let mut file = tempfile::tempfile()?;
        let mut offsets = vec![(0, 0); script.length as usize];
        let mut next = 0;
        let mut png = std::io::Cursor::new(Vec::new());
        let rows = shoot(
            state,
            pixels,
            script,
            Selection {
                preview: true,
                ..Default::default()
            },
            progress,
            |number, rgb| {
                png.set_position(0);
                png.get_mut().clear();
                rgb.write_to(&mut png, image::ImageFormat::Png)?;
                file.write_all(png.get_ref())?;
                let len = png.get_ref().len() as u64;
                offsets[number as usize] = (next, len);
                next += len;
                Ok(())
            },
        )?;
        Ok(Self {
            file,
            offsets,
            rows,
        })
    }

    fn frame(&mut self, number: u32) -> Result<Still> {
        use std::io::{Read, Seek, SeekFrom};
        let row = &self.rows[number as usize];
        let (start, size) = self.offsets[number as usize];
        self.file.seek(SeekFrom::Start(start))?;
        let mut bytes = vec![0; size as usize];
        self.file.read_exact(&mut bytes)?;
        let image =
            image::load_from_memory_with_format(&bytes, image::ImageFormat::Png)?.into_rgba8();
        Ok(Still {
            number,
            image,
            camera: row.camera,
            digest: row.scene_sha256.clone(),
        })
    }
}

#[derive(Default)]
pub(super) struct Preview {
    renderer: Option<Renderer>,
    cursor: Option<Cursor>,
    cache: std::collections::VecDeque<Still>,
    prepared: Option<Prepared>,
}

impl Preview {
    pub(super) fn seek(
        &mut self,
        state: &RenderState,
        pixels: &image::RgbaImage,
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
        if self.renderer.is_none() {
            let size = Selection {
                preview: true,
                ..Default::default()
            }
            .size(script);
            self.renderer = Some(Renderer::new(state.clone(), size, pixels)?);
        }
        let renderer = self.renderer.as_mut().unwrap();
        let (index, local) = script.locate(number);
        let shot = &script.shots[index];
        if self
            .cursor
            .as_ref()
            .is_none_or(|c| c.shot != index || c.next > local)
        {
            let scene = Scene::new(shot)?;
            renderer.stage(&scene);
            self.cursor = Some(Cursor {
                scene,
                next: 0,
                shot: index,
            });
        }
        let c = self.cursor.as_mut().unwrap();
        loop {
            ensure!(!stop.load(Ordering::Relaxed), "Preview cancelled");
            let f = c.next;
            let frame = step(script, shot, &mut c.scene, f)?;
            renderer.step(&c.scene, &frame);
            c.next += 1;
            if f == local {
                return Ok(Still {
                    number,
                    image: renderer.image(&c.scene, shot, &frame)?,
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
        pixels: image::RgbaImage,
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
                let mut last = None;
                let progress = |n, total| -> Result<()> {
                    ensure!(!stop.load(Ordering::Relaxed), "Cancelled");
                    if last != Some(n) && (n % 4 == 0 || n + 1 >= total) {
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
                        .seek(&state, &pixels, &script, n, &stop)
                        .map(Reply::Still),
                    Request::Check => check(&script, progress)
                        .map(|_| Reply::Done(format!("Checked {}", frame_count(script.length)))),
                    Request::Prepare => {
                        preview = Preview::default();
                        Prepared::new(state.clone(), &pixels, &script, progress).map(|take| {
                            preview.prepared = Some(take);
                            Reply::Prepared
                        })
                    }
                    Request::Export(selection, dir) => {
                        preview.renderer = None;
                        preview.cursor = None;
                        record(
                            state.clone(),
                            &pixels,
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
                    preview.cursor = None;
                    Reply::Failed(format!("{err:#}"))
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
