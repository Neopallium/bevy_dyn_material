use crate::extended_material::{
    ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
};
use bevy::{
    mesh::MeshVertexBufferLayoutRef, prelude::*, reflect::Reflect, render::render_resource::*,
};

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct MaterialShaders {
    pub vertex: Option<Handle<Shader>>,
    pub fragment: Option<Handle<Shader>>,
}

pub type StandardDynMaterial = ExtendedMaterial<StandardMaterial, DynMaterial>;

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
#[bind_group_data(MaterialShaders)]
#[reflect(Default, Debug)]
pub struct DynMaterial {
    #[reflect(ignore)]
    pub shaders: MaterialShaders,
}

impl Default for DynMaterial {
    fn default() -> Self {
        Self {
            shaders: Default::default(),
        }
    }
}

impl From<&DynMaterial> for MaterialShaders {
    fn from(material: &DynMaterial) -> Self {
        material.shaders.clone()
    }
}

impl MaterialExtension for DynMaterial {
    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        //eprintln!("-- mesh.layout={layout:#?}");
        //eprintln!("-- pipeline.layout={:#?}", descriptor.layout);
        if let Some(new_vertex) = key.bind_group_data.vertex {
            descriptor.vertex.shader = new_vertex;
        }

        if let Some(new_fragment) = key.bind_group_data.fragment {
            if let Some(fragment) = descriptor.fragment.as_mut() {
                fragment.shader = new_fragment;
            }
        }

        Ok(())
    }
}

#[derive(Default, Clone, Debug)]
pub struct DynMaterialPlugin;

impl Plugin for DynMaterialPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<StandardDynMaterial>::default())
            .register_asset_reflect::<StandardDynMaterial>()
            .register_asset_reflect::<DynMaterial>();
    }
}
