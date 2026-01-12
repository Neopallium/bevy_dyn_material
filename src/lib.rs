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

/// Dynamic material plugin for Bevy.
///
/// Multiple instances can be added to support different dynamic material types.
#[derive(Default, Clone, Debug)]
pub struct DynMaterialPlugin<const I: usize = 1>;

impl<const I: usize> Plugin for DynMaterialPlugin<I> {
    fn build(&self, app: &mut App) {
        // Register instance `I` of `DynMaterial<I>` and extended `StandardDynMaterial<I>`.
        app.add_plugins(MaterialPlugin::<StandardDynMaterial<I>>::default())
            .add_plugins(MaterialPlugin::<DynMaterial<I>>::default())
            .register_asset_reflect::<StandardDynMaterial<I>>()
            .register_asset_reflect::<DynMaterial<I>>();
    }
}
