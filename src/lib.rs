//! Shader graph for Bevy engine.

extern crate alloc;

pub mod extended_material;
pub mod material;
pub use material::*;

use bevy::{
    app::{App, Plugin},
    pbr::MaterialPlugin,
    prelude::*,
};

#[derive(Default, Clone, Debug)]
pub struct DynMaterialPlugin;

impl Plugin for DynMaterialPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<StandardDynMaterial>::default())
            .add_plugins(MaterialPlugin::<DynMaterial>::default())
            .register_asset_reflect::<StandardDynMaterial>()
            .register_asset_reflect::<DynMaterial>();
    }
}
