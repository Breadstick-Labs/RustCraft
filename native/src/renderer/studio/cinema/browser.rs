//! One module worker owns the GPU and a single applied script per Studio tab.
use super::*;
use std::cell::LazyCell;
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
pub fn chest_sound(id: u16, opening: bool) -> Result<Vec<f32>, String> {
    let b = Block::from_item(id, 0)
        .filter(|b| b.is_chest())
        .ok_or("Unknown chest")?;
    Ok(chest::render(b, opening, 1., 4))
}

#[wasm_bindgen]
pub struct Studio {
    state: Option<RenderState>,
    film: Script,
    reader: Option<reader::Reader>,
    // After Retry, a restored inspector can draw before its first search.
    catalog: LazyCell<inspector::Catalog>,
    bench: Option<inspector::Bench>,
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
            catalog: LazyCell::new(inspector::Catalog::new),
            bench: None,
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

    pub fn search(&self, filter: &str, query: &str) -> Result<String, String> {
        self.catalog.search(filter, query).map_err(diagnostic)
    }

    pub fn detail(&self, states: bool, index: usize) -> Result<String, String> {
        self.catalog
            .detail(states, index)
            .map(|v| v.to_string())
            .map_err(diagnostic)
    }

    pub async fn inspect(&mut self, params: &str) -> Result<Vec<u8>, String> {
        self.reader = None;
        let options: inspector::Options =
            serde_json::from_str(params).map_err(|e| e.to_string())?;
        let state = self.gpu().await?;
        inspector::Bench::prepare(&mut self.bench, state, options.look)
            .render(&self.catalog, options)
            .await
            .map_err(diagnostic)
    }

    pub async fn icons(
        &mut self,
        states: bool,
        indices: Vec<u32>,
        storybook: bool,
    ) -> Result<Vec<u8>, String> {
        self.reader = None;
        let state = self.gpu().await?;
        let look = if storybook {
            Look::Storybook
        } else {
            Look::Classic
        };
        inspector::Bench::prepare(&mut self.bench, state, look)
            .icons(&self.catalog, states, indices)
            .await
            .map_err(diagnostic)
    }

    async fn gpu(&mut self) -> Result<RenderState, String> {
        if self.state.is_none() {
            let config = WgpuConfiguration::default();
            let instance = config.wgpu_setup.new_instance().await;
            self.state = Some(
                RenderState::create(&config, &instance, None, None, 1, false)
                    .await
                    .map_err(|e| format!("WebGPU could not start. {e}"))?,
            );
        }
        Ok(self.state.as_ref().unwrap().clone())
    }

    pub async fn frame(&mut self, number: u32) -> Result<Vec<u8>, String> {
        self.bench = None;
        if self.reader.is_none() {
            let state = self.gpu().await?;
            self.reader =
                Some(reader::Reader::new(state, self.size(), &Art::default()).map_err(diagnostic)?);
        }
        let reader = self.reader.as_mut().unwrap();
        let still = reader
            .frame(&self.film, number, &mut || Ok(()))
            .await
            .map_err(diagnostic)?;
        Ok(still.image.into_raw())
    }
}
