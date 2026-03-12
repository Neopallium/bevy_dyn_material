use bevy::{
    ecs::system::{SystemParamItem, lifetimeless::SRes},
    mesh::MeshVertexBufferLayoutRef,
    pbr::*,
    prelude::*,
    reflect::Reflect,
    render::{
        render_asset::RenderAssets,
        render_resource::{
            binding_types::{sampler, texture_2d, uniform_buffer_sized},
            *,
        },
        renderer::RenderDevice,
        texture::{FallbackImage, GpuImage},
    },
    shader::Shader,
};
use uuid::Uuid;

mod uniforms;
pub use uniforms::*;

/// Maximum number of dynamic textures supported in a DynMaterial.
pub const MAX_DYN_TEXTURE_COUNT: usize = 4;
/// Starting binding index for dynamic material uniforms.
pub const DYN_MATERIAL_BINDING_START: u32 = 100;

#[derive(Clone, Debug, Default)]
pub struct MaterialShaders {
    pub vertex: Option<Handle<Shader>>,
    pub fragment: Option<Handle<Shader>>,
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct MaterialShadersKey {
    pub vertex: Option<AssetId<Shader>>,
    pub fragment: Option<AssetId<Shader>>,
}

pub fn add_shader_uuid(shaders: &mut Assets<Shader>, shader: Shader) -> Handle<Shader> {
    let handle: Handle<Shader> = Uuid::new_v4().into();
    let _ = shaders.insert(&handle, shader);
    handle
}

fn handle_from_asset_id<A: Asset>(id: AssetId<A>) -> Handle<A> {
    match id {
        AssetId::Uuid { uuid } => uuid.into(),
        AssetId::Index { .. } => Handle::default(),
    }
}

pub type StandardDynMaterial<const I: usize = 1> =
    ExtendedMaterial<StandardMaterial, DynMaterial<I>>;
pub type StandardDynMaterial2 = StandardDynMaterial<2>;
pub type DynMaterial2 = DynMaterial<2>;

#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct DynTextureBindingType {
    pub sampler: Option<SamplerBindingType>,
    pub sample_type: TextureSampleType,
    pub view_dimension: TextureViewDimension,
    pub multisampled: bool,
    pub visiblity: ShaderStages,
}

impl Default for DynTextureBindingType {
    fn default() -> Self {
        Self {
            sampler: Some(SamplerBindingType::Filtering),
            sample_type: TextureSampleType::Float { filterable: true },
            view_dimension: TextureViewDimension::D2,
            multisampled: false,
            visiblity: ShaderStages::FRAGMENT,
        }
    }
}

#[derive(Reflect, Default, Debug, Clone)]
#[reflect(Default, Debug)]
pub struct DynTexture {
    pub name: String,
    pub texture: Handle<Image>,
    #[reflect(ignore)]
    pub binding_type: DynTextureBindingType,
}

#[derive(Asset, Reflect, Default, Debug, Clone)]
#[reflect(Default, Debug)]
pub struct DynMaterial<const I: usize = 1> {
    pub uniform: DynUniforms,
    pub textures: Vec<DynTexture>,
    #[reflect(ignore)]
    pub shaders: MaterialShaders,
}

impl<const I: usize> DynMaterial<I> {
    pub fn push_value(&mut self, name: String, value: DynMaterialValue) {
        self.uniform.push_value(name, value);
    }

    pub fn add_texture_2d(&mut self, name: String, texture: Handle<Image>) {
        if self.textures.len() < MAX_DYN_TEXTURE_COUNT {
            self.textures.push(DynTexture {
                name,
                texture,
                ..Default::default()
            });
        } else {
            eprintln!(
                "DynMaterial: maximum number of textures ({}) reached, cannot add more.",
                MAX_DYN_TEXTURE_COUNT
            );
        }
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
        // Add texture and sampler bindings.
        for (idx, texture) in self.textures.iter().enumerate() {
            let name = if texture.name.is_empty() {
                format!("texture_{}", idx)
            } else {
                texture.name.clone()
            };
            let texture_idx = DYN_MATERIAL_BINDING_START + 1 + (idx * 2) as u32;
            let sampler_idx = texture_idx + 1;
            code.push_str(&format!(
                r#"@group(#{{MATERIAL_BIND_GROUP}}) @binding({texture_idx}) var {name}_texture: texture_2d<f32>;
@group(#{{MATERIAL_BIND_GROUP}}) @binding({sampler_idx}) var {name}_sampler: sampler;
"#));
        }
        code
    }
}

impl<const I: usize> From<&DynMaterial<I>> for MaterialShadersKey {
    fn from(material: &DynMaterial<I>) -> Self {
        Self {
            vertex: material.shaders.vertex.as_ref().map(|h| h.id()),
            fragment: material.shaders.fragment.as_ref().map(|h| h.id()),
        }
    }
}

impl<const I: usize> AsBindGroup for DynMaterial<I> {
    type Data = MaterialShadersKey;

    type Param = (SRes<RenderAssets<GpuImage>>, SRes<FallbackImage>);

    fn bind_group_data(&self) -> Self::Data {
        MaterialShadersKey::from(self)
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
            let texture = self.textures.get(idx).map(|t| &t.texture);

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
            uniform_buffer_sized(false, None).build(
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

        //eprintln!(
        //    "Number of DynMaterial bind group layout entries: {} for material {}",
        //    entries.len(),
        //    std::any::type_name::<Self>(),
        //);
        entries
    }

    fn label() -> Option<&'static str> {
        Some("DynMaterial_bind_group")
    }
}

impl<const I: usize> MaterialExtension for DynMaterial<I> {
    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(vertex_id) = key.bind_group_data.vertex {
            descriptor.vertex.shader = handle_from_asset_id(vertex_id);
        }

        if let Some(fragment_id) = key.bind_group_data.fragment {
            if let Some(fragment) = descriptor.fragment.as_mut() {
                fragment.shader = handle_from_asset_id(fragment_id);
            }
        }

        Ok(())
    }
}

impl<const I: usize> Material for DynMaterial<I> {
    fn specialize(
        _pipeline: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _layout: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        //eprintln!("-- mesh.layout={layout:#?}");
        //eprintln!("-- pipeline.layout={:#?}", descriptor.layout);
        if let Some(vertex_id) = key.bind_group_data.vertex {
            descriptor.vertex.shader = handle_from_asset_id(vertex_id);
        }

        if let Some(fragment_id) = key.bind_group_data.fragment {
            if let Some(fragment) = descriptor.fragment.as_mut() {
                fragment.shader = handle_from_asset_id(fragment_id);
            }
        }

        Ok(())
    }
}
