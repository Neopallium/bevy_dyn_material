use bevy::{prelude::*, reflect::Reflect, render::render_resource::*};
use core::num::NonZero;
use encase::{
    ShaderType,
    private::{BufferMut, WriteInto, Writer},
};

use super::*;

/// Maximum size of dynamic uniforms in bytes.
pub const MAX_DYN_UNIFORM_DATA_SIZE: u64 = 4096;

/// Represents a dynamic material value.
#[derive(Clone, Debug, Reflect)]
pub enum DynMaterialValue {
    Int(i32),
    UInt(u32),
    Float(f32),
    IVec2(IVec2),
    IVec3(IVec3),
    IVec4(IVec4),
    UVec2(UVec2),
    UVec3(UVec3),
    UVec4(UVec4),
    Vec2(Vec2),
    Vec3(Vec3),
    Vec4(Vec4),
    Color(Color),
    Mat2(Mat2),
    Mat3(Mat3),
    Mat4(Mat4),
}

// This is used as the `T` to create the `Writer` in the `From` impl below.
const DYN_UNIFORM_DATA: DynUniformData = DynUniformData(vec![]);

fn padding_write_into<T: WriteInto + ShaderSize, B: BufferMut>(
    val: T,
    written: &mut u64,
    writer: &mut Writer<B>,
) {
    // Calculate padding to align to T's alignment
    let aligment = T::SHADER_SIZE.get();
    let padding = (aligment - (*written % aligment)) % aligment;
    writer.advance(padding as usize);

    // Write the value
    let size = val.size().get();
    val.write_into(writer);
    *written += padding + size;
}

impl<const I: usize> From<&DynMaterial<I>> for DynUniformData {
    fn from(material: &DynMaterial<I>) -> Self {
        let mut data = DynUniformData::default();
        let mut writer = Writer::new(&DYN_UNIFORM_DATA, &mut data.0, 0)
            .expect("Failed to create Writer for DynUniformData");
        let mut written = 0u64;
        for (_name, value) in &material.uniform.0 {
            // Write values with correct alignment
            match value {
                DynMaterialValue::Int(v) => {
                    padding_write_into(*v, &mut written, &mut writer);
                }
                DynMaterialValue::UInt(v) => {
                    padding_write_into(*v, &mut written, &mut writer);
                }
                DynMaterialValue::Float(v) => {
                    padding_write_into(*v, &mut written, &mut writer);
                }
                DynMaterialValue::IVec2(v) => {
                    padding_write_into(*v, &mut written, &mut writer);
                }
                DynMaterialValue::IVec3(v) => {
                    padding_write_into(*v, &mut written, &mut writer);
                }
                DynMaterialValue::IVec4(v) => {
                    padding_write_into(*v, &mut written, &mut writer);
                }
                DynMaterialValue::UVec2(v) => {
                    padding_write_into(*v, &mut written, &mut writer);
                }
                DynMaterialValue::UVec3(v) => {
                    padding_write_into(*v, &mut written, &mut writer);
                }
                DynMaterialValue::UVec4(v) => {
                    padding_write_into(*v, &mut written, &mut writer);
                }
                DynMaterialValue::Vec2(v) => {
                    padding_write_into(*v, &mut written, &mut writer);
                }
                DynMaterialValue::Vec3(v) => {
                    padding_write_into(*v, &mut written, &mut writer);
                }
                DynMaterialValue::Vec4(v) => {
                    padding_write_into(*v, &mut written, &mut writer);
                }
                DynMaterialValue::Color(v) => {
                    let val = LinearRgba::from(*v).to_vec4();
                    padding_write_into(val, &mut written, &mut writer);
                }
                DynMaterialValue::Mat2(v) => {
                    padding_write_into(*v, &mut written, &mut writer);
                }
                DynMaterialValue::Mat3(v) => {
                    padding_write_into(*v, &mut written, &mut writer);
                }
                DynMaterialValue::Mat4(v) => {
                    padding_write_into(*v, &mut written, &mut writer);
                }
            }
        }

        data
    }
}

/// A dynamic uniform struct.
#[derive(Clone, Debug, Reflect, Default)]
pub struct DynUniforms(pub Vec<(String, DynMaterialValue)>);

impl DynUniforms {
    pub fn push_value(&mut self, name: String, value: DynMaterialValue) {
        self.0.push((name, value));
    }

    pub fn shader_fields(&self) -> String {
        let mut fields = String::new();
        for (name, value) in &self.0 {
            let field_type = match value {
                DynMaterialValue::Int(_) => "i32",
                DynMaterialValue::UInt(_) => "u32",
                DynMaterialValue::Float(_) => "f32",
                DynMaterialValue::IVec2(_) => "vec2<i32>",
                DynMaterialValue::IVec3(_) => "vec3<i32>",
                DynMaterialValue::IVec4(_) => "vec4<i32>",
                DynMaterialValue::UVec2(_) => "vec2<u32>",
                DynMaterialValue::UVec3(_) => "vec3<u32>",
                DynMaterialValue::UVec4(_) => "vec4<u32>",
                DynMaterialValue::Vec2(_) => "vec2<f32>",
                DynMaterialValue::Vec3(_) => "vec3<f32>",
                DynMaterialValue::Vec4(_) | DynMaterialValue::Color(_) => "vec4<f32>",
                DynMaterialValue::Mat2(_) => "mat2x2<f32>",
                DynMaterialValue::Mat3(_) => "mat3x3<f32>",
                DynMaterialValue::Mat4(_) => "mat4x4<f32>",
            };
            fields.push_str(&format!("  {}: {},\n", name, field_type));
        }
        fields
    }
}

/// A dynamic material uniform data.
#[derive(Clone, Debug, Reflect, Default)]
pub struct DynUniformData(Vec<u8>);

impl AsRef<[u8]> for DynUniformData {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl ShaderType for DynUniformData {
    type ExtraMetadata = ();
    const METADATA: encase::private::Metadata<()> =
        encase::private::Metadata::from_alignment_and_size(16, MAX_DYN_UNIFORM_DATA_SIZE).pod();
    fn min_size() -> NonZero<u64> {
        NonZero::new(MAX_DYN_UNIFORM_DATA_SIZE).unwrap()
    }
    fn size(&self) -> NonZero<u64> {
        Self::min_size()
    }
}

impl WriteInto for DynUniformData {
    fn write_into<B: BufferMut>(&self, writer: &mut Writer<B>) {
        writer.write_slice(&self.0);
    }
}
