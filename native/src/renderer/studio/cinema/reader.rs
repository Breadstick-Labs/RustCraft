use super::*;

#[derive(Clone)]
pub(super) struct Still {
    pub number: u32,
    pub image: image::RgbaImage,
    pub camera: Camera,
    pub digest: String,
}

struct Cursor {
    scene: Scene,
    next: u32,
    shot: usize,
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

    #[cfg(not(target_arch = "wasm32"))]
    pub fn seek(
        &mut self,
        script: &Script,
        number: u32,
        stop: &std::sync::atomic::AtomicBool,
    ) -> Result<Still> {
        self.seek_checked(script, number, &mut || -> Result<()> {
            if stop.load(std::sync::atomic::Ordering::Relaxed) {
                return Err(
                    std::io::Error::new(std::io::ErrorKind::Interrupted, "Cancelled").into(),
                );
            }
            Ok(())
        })
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn seek_checked(
        &mut self,
        script: &Script,
        number: u32,
        check: &mut dyn FnMut() -> Result<()>,
    ) -> Result<Still> {
        pollster::block_on(self.frame(script, number, check))
    }

    pub async fn frame(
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
                    image: renderer
                        .image(&c.scene, script, shot, &frame, check)
                        .await?,
                    camera: frame.cameras[0],
                    digest: frame.digest,
                });
            }
        }
    }
}
