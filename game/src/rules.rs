//! Names and numbers from game.json. Edit that file and restart; no code needed.
use crate::factory::Kind;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Item id -> how many.
pub type Cost = BTreeMap<u8, u64>;

#[derive(Deserialize, Serialize)]
pub struct Rules {
    pub eras: Vec<Era>,
    /// The era story worlds are in, counting from 0. Creative ignores it.
    pub era: usize,
    pub blueprint: Unlock,
    /// How many of one item its storage tank holds in story worlds.
    pub tank: u64,
    /// What each tile of concrete pad costs.
    pub pad_cost: Cost,
    pub items: Vec<Item>,
    pub buildings: Vec<Building>,
    pub recipes: Vec<Recipe>,
}

#[derive(Deserialize, Serialize)]
pub struct Era { pub name: String, pub goal: String }

/// Something that opens in a later era.
#[derive(Deserialize, Serialize)]
pub struct Unlock { pub era: usize, pub needs: String }

#[derive(Deserialize, Serialize)]
pub struct Item {
    pub id: u8,
    pub name: String,
    pub symbol: String,
    pub color: String,
    pub era: usize,
    pub group: String,
    /// How many one gather by hand gives.
    pub gather: u32,
    /// Fluids can't ride on belts; they'll need pipes.
    #[serde(default)]
    pub fluid: bool,
}

#[derive(Deserialize, Serialize)]
pub struct Building {
    pub kind: Kind,
    pub name: String,
    pub group: String,
    /// Tiles across; everything is square.
    pub size: i32,
    pub era: usize,
    /// Must stand on a concrete pad.
    pub pad: bool,
    pub cost: Cost,
    /// Kilowatts it needs to run.
    #[serde(default)]
    pub power: u32,
    pub about: String,
}

#[derive(Deserialize, Serialize)]
pub struct Recipe {
    pub id: u32,
    pub machine: Kind,
    #[serde(rename = "in")]
    pub needs: BTreeMap<u8, u32>,
    #[serde(rename = "out")]
    pub makes: (u8, u32),
    pub ticks: u32,
}

impl Rules {
    pub fn parse(text: &str) -> Result<Rules, String> {
        let r: Rules = serde_json::from_str(text).map_err(|e| e.to_string())?;
        let eras = r.eras.len();
        if r.era >= eras || r.blueprint.era >= eras { return Err("an era number is past the end of the eras list".into()); }
        for id in worldgen::item::FOUND {
            if r.item(id).is_none() { return Err(format!("item {id} is missing")); }
        }
        for i in &r.items {
            if i.id == 0 || i.id > 31 { return Err(format!("{}: item ids go from 1 to 31", i.name)); }
            if i.era >= eras { return Err(format!("{} needs an era that doesn't exist", i.name)); }
        }
        let known = |what: &str, ids: Vec<u8>| match ids.into_iter().find(|id| r.item(*id).is_none()) {
            Some(id) => Err(format!("{what} uses item {id}, which isn't in the items list")),
            None => Ok(()),
        };
        known("pad_cost", r.pad_cost.keys().copied().collect())?;
        for b in &r.buildings { known(&b.name, b.cost.keys().copied().collect())?; }
        for x in &r.recipes {
            known(&format!("recipe {}", x.id), x.needs.keys().copied().chain([x.makes.0]).collect())?;
            if x.ticks == 0 || x.needs.is_empty() { return Err(format!("recipe {} needs ingredients and a time", x.id)); }
        }
        for kind in Kind::ALL {
            if !r.buildings.iter().any(|b| b.kind == kind) { return Err(format!("the building {kind:?} is missing")); }
        }
        Ok(r)
    }
    pub fn item(&self, id: u8) -> Option<&Item> { self.items.iter().find(|i| i.id == id) }
    pub fn building(&self, kind: Kind) -> &Building { self.buildings.iter().find(|b| b.kind == kind).expect("checked when loaded") }
    pub fn recipe(&self, id: u32) -> Option<&Recipe> { self.recipes.iter().find(|r| r.id == id) }
}
