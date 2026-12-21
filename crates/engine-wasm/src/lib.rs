use serde::{de::DeserializeOwned, Serialize};
use shutout_engine::Engine as Core;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Engine(Core);

fn json<T: Serialize>(value: T) -> Result<String, String> {
    serde_json::to_string(&value).map_err(|e| e.to_string())
}

fn parse<T: DeserializeOwned>(source: &str) -> Result<T, String> {
    serde_json::from_str(source).map_err(|e| e.to_string())
}

#[wasm_bindgen]
impl Engine {
    #[wasm_bindgen(constructor)]
    pub fn new(bundle_json: &str, people_json: &str) -> Result<Engine, String> {
        Core::new(bundle_json, people_json).map(Self)
    }

    pub fn group(&self, use_id: &str) -> Result<String, String> {
        json(self.0.group(use_id)?)
    }

    pub fn crowd(&self, use_id: &str, nct: &str) -> Result<String, String> {
        json(self.0.crowd(use_id, nct)?)
    }

    pub fn everywhere(&self, use_id: &str, split: Option<String>) -> Result<String, String> {
        json(self.0.everywhere(use_id, split.as_deref())?)
    }

    pub fn me(&self, nct: &str, facts_json: &str, answers_json: &str) -> Result<String, String> {
        let answers = parse::<BTreeMap<String, Option<bool>>>(answers_json)?
            .into_iter()
            .filter_map(|(question, answer)| answer.map(|answer| (question, answer)))
            .collect();
        json(self.0.me(nct, &parse(facts_json)?, &answers)?)
    }

    pub fn limits(&self, nct: &str) -> Result<String, String> {
        json(self.0.limits(nct)?)
    }

    pub fn what_if(&self, use_id: &str, nct: &str, changes_json: &str) -> Result<String, String> {
        let changes: Vec<_> = parse(changes_json)?;
        json(self.0.what_if(use_id, nct, &changes)?)
    }
}
use std::collections::BTreeMap;
