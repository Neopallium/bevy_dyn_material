use crate::extended_material::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey};
use bevy::{
    ecs::system::{SystemParamItem, lifetimeless::SRes},
    mesh::MeshVertexBufferLayoutRef,
    pbr::{MaterialPipeline, MaterialPipelineKey},
    prelude::*,
    reflect::Reflect,
    render::{
        render_asset::RenderAssets,
        render_resource::{
            binding_types::{sampler, texture_2d, uniform_buffer},
            *,
        },
        renderer::RenderDevice,
        texture::{FallbackImage, GpuImage},
    },
};

mod uniforms;
pub use uniforms::*;

/// Maximum number of dynamic textures supported in a DynMaterial.
pub const MAX_DYN_TEXTURE_COUNT: usize = 4;
/// Starting binding index for dynamic material uniforms.
pub const DYN_MATERIAL_BINDING_START: u32 = 100;

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct MaterialShaders {
    pub vertex: Option<Handle<Shader>>,
    pub fragment: Option<Handle<Shader>>,
}

pub type StandardDynMaterial = ExtendedMaterial<StandardMaterial, DynMaterial>;

#[derive(Asset, Reflect, Debug, Clone)]
#[reflect(Default, Debug)]
pub struct DynMaterial {
    pub uniform: DynUniforms,
    pub textures_2d: Vec<Handle<Image>>,
    #[reflect(ignore)]
    pub shaders: MaterialShaders,
}

impl Default for DynMaterial {
    fn default() -> Self {
        Self {
            uniform: Default::default(),
            textures_2d: vec![],
            shaders: Default::default(),
        }
    }
}

impl DynMaterial {
    pub fn push_value(&mut self, name: String, value: DynMaterialValue) {
        self.uniform.push_value(name, value);
    }

    pub fn shader_fields(&self) -> String {
        self.uniform.shader_fields()
    }

    pub fn shader_code_bindings(&self, uniform_ty_name: &str, uniform_name: &str) -> String {
        let mut code = String::new();
        code.push_str(&format!("struct {uniform_ty_name} {{\n"));
        code.push_str(self.shader_fields().as_str());
        code.push_str(&format!(r#"}};
@group(#{{MATERIAL_BIND_GROUP}}) @binding({DYN_MATERIAL_BINDING_START}) var<uniform> {uniform_name}: {uniform_ty_name};
"#));
        code
    }
}

impl From<&DynMaterial> for MaterialShaders {
    fn from(material: &DynMaterial) -> Self {
        material.shaders.clone()
    }
}

impl AsBindGroup for DynMaterial {
    type Data = MaterialShaders;

    type Param = (SRes<RenderAssets<GpuImage>>, SRes<FallbackImage>);

    fn bind_group_data(&self) -> Self::Data {
        MaterialShaders::from(self)
    }

    fn unprepared_bind_group(
        &self,
        _layout: &BindGroupLayout,
        render_device: &RenderDevice,
        (image_assets, fallback_image): &mut SystemParamItem<'_, '_, Self::Param>,
        _force_no_bindless: bool,
    ) -> std::result::Result<UnpreparedBindGroup, AsBindGroupError> {
        let data: DynUniformData = DynUniformData::from(self);
        let mut bindings = vec![(
            DYN_MATERIAL_BINDING_START,
            OwnedBindingResource::Buffer(render_device.create_buffer_with_data(
                &BufferInitDescriptor {
                    label: Some("DynMaterial_uniform_buffer"),
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    contents: data.as_ref(),
                },
            )),
        )];

        for idx in 0..MAX_DYN_TEXTURE_COUNT {
            let binding_idx = DYN_MATERIAL_BINDING_START + bindings.len() as u32;
            let texture = self.textures_2d.get(idx);

            // Get the texture view and sampler for the texture or fallback image.
            let (texture_view, sampler) = if let Some(image) = &texture {
                let gpu_image = image_assets
                    .get(*image)
                    .ok_or_else(|| AsBindGroupError::RetryNextUpdate)?;
                (gpu_image.texture_view.clone(), gpu_image.sampler.clone())
            } else {
                (
                    fallback_image.d2.texture_view.clone(),
                    fallback_image.d2.sampler.clone(),
                )
            };

            // Texture binding.
            bindings.push((
                binding_idx,
                OwnedBindingResource::TextureView(TextureViewDimension::D2, texture_view),
            ));
            // Sampler binding.
            bindings.push((
                binding_idx + 1,
                OwnedBindingResource::Sampler(SamplerBindingType::Filtering, sampler),
            ));
        }

        Ok(UnpreparedBindGroup {
            bindings: BindingResources(bindings),
        })
    }

    fn bind_group_layout_entries(
        _render_device: &RenderDevice,
        _force_no_bindless: bool,
    ) -> Vec<BindGroupLayoutEntry>
    where
        Self: Sized,
    {
        let mut entries = vec![
            // Uniform buffer slot.
            uniform_buffer::<DynUniformData>(false).build(
                DYN_MATERIAL_BINDING_START,
                ShaderStages::VERTEX | ShaderStages::FRAGMENT,
            ),
        ];

        // Texture and sampler slots.
        for _ in 0..MAX_DYN_TEXTURE_COUNT {
            let idx = DYN_MATERIAL_BINDING_START + entries.len() as u32;
            // Texture slot
            entries.push(
                texture_2d(TextureSampleType::Float { filterable: true })
                    .build(idx, ShaderStages::FRAGMENT),
            );
            // Sampler slot
            entries.push(
                sampler(SamplerBindingType::Filtering).build(idx + 1, ShaderStages::FRAGMENT),
            );
        }

        eprintln!(
            "Number of DynMaterial bind group layout entries: {}",
            entries.len()
        );
        entries
    }

    fn label() -> Option<&'static str> {
        Some("DynMaterial_bind_group")
    }
}

impl MaterialExtension for DynMaterial {
    fn specialize(
        pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let key = MaterialPipelineKey {
            mesh_key: key.mesh_key,
            bind_group_data: key.bind_group_data,
        };
        <Self as Material>::specialize(pipeline, descriptor, layout, key)
    }
}

impl Material for DynMaterial {
    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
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
