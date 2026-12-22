//! One module worker owns the GPU and a single applied script per Studio tab.
use super::*;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn examples() -> String {
    serde_json::to_string(
        &std::iter::once(("Bench", STARTER))
            .chain(EXAMPLES.iter().map(|&(_, title, text)| (title, text)))
            .collect::<Vec<_>>(),
    )
    .unwrap()
}

#[wasm_bindgen]
pub struct Studio {
    state: Option<RenderState>,
    film: Script,
    reader: Option<reader::Reader>,
}

fn diagnostic(error: anyhow::Error) -> String {
    format!("{error:#}")
}

#[wasm_bindgen]
impl Studio {
    #[wasm_bindgen(constructor)]
    pub fn new(text: &str) -> Result<Studio, String> {
        let film = Script::compile(text, Look::Classic, &Library::default()).map_err(diagnostic)?;
        Ok(Self {
            state: None,
            film,
            reader: None,
        })
    }

    fn size(&self) -> [u32; 2] {
        Selection {
            preview: true,
            ..Default::default()
        }
        .size(&self.film)
    }

    pub fn info(&self) -> String {
        let film = &self.film;
        let shots: Vec<_> = film.shots.iter().map(|shot| {
            serde_json::json!({"name": shot.name, "begin": shot.begin, "frame": film.number(shot, 0)})
        }).collect();
        serde_json::json!({
            "fps": film.fps, "length": film.length, "start": film.start,
            "size": self.size(), "shots": shots
        })
        .to_string()
    }

    pub fn apply(&mut self, text: &str) -> Result<(), String> {
        self.reader = None;
        self.film =
            Script::compile(text, Look::Classic, &Library::default()).map_err(diagnostic)?;
        Ok(())
    }

    pub async fn frame(&mut self, number: u32) -> Result<Vec<u8>, String> {
        if self.reader.is_none() {
            if self.state.is_none() {
                let config = WgpuConfiguration::default();
                let instance = config.wgpu_setup.new_instance().await;
                self.state = Some(
                    RenderState::create(&config, &instance, None, None, 1, false)
                        .await
                        .map_err(|e| format!("WebGPU could not start. {e}"))?,
                );
            }
            self.reader = Some(
                reader::Reader::new(
                    self.state.as_ref().unwrap().clone(),
                    self.size(),
                    &Art::default(),
                )
                .map_err(diagnostic)?,
            );
        }
        let reader = self.reader.as_mut().unwrap();
        let still = reader
            .frame(&self.film, number, &mut || Ok(()))
            .await
            .map_err(diagnostic)?;
        Ok(still.image.into_raw())
    }
}
