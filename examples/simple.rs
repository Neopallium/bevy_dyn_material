//! A shader and a material that uses it.

use bevy::{
    diagnostic::{FrameTimeDiagnosticsPlugin, LogDiagnosticsPlugin},
    input::common_conditions::input_toggle_active,
    prelude::*,
};
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};

use bevy_dyn_material::*;

fn main() {
    let mut app = App::new();

    app.add_plugins((
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Dynamic Material editor".into(),
                    ..default()
                }),
                ..default()
            })
            .set(AssetPlugin { ..default() }),
        EguiPlugin::default(),
        LogDiagnosticsPlugin::default(),
        FrameTimeDiagnosticsPlugin::default(),
    ));

    app.add_plugins(DynMaterialPlugin::<1>)
        .add_plugins(DynMaterialPlugin::<2>)
        .add_plugins(
            bevy_inspector_egui::quick::WorldInspectorPlugin::default()
                .run_if(input_toggle_active(false, KeyCode::Escape)),
        )
        .add_plugins(bevy_panorbit_camera::PanOrbitCameraPlugin)
        .add_systems(Startup, setup)
        .add_systems(
            EguiPrimaryContextPass,
            (
                shader_editor_mat::<1>,
                shader_editor_mat::<2>,
                update_shader_bindings::<1>,
                update_shader_bindings::<2>,
            ),
        )
        .add_systems(Update, handle_quit);

    app.run();
}

fn handle_quit(input: Res<ButtonInput<KeyCode>>, mut exit: MessageWriter<AppExit>) {
    if input.pressed(KeyCode::KeyQ) {
        exit.write(AppExit::Success);
    }
}

fn create_dyn_material<const I: usize>(color: Color) -> DynMaterial<I> {
    let mut material = DynMaterial::default();
    // Set some values in the dynamic material.
    material.push_value("float".to_string(), DynMaterialValue::Float(0.5));
    material.push_value("float2".to_string(), DynMaterialValue::Float(0.2));
    material.push_value("color".to_string(), DynMaterialValue::Color(color));
    material.push_value("float3".to_string(), DynMaterialValue::Float(0.1));
    material
}

const START_DYN_MATERIAL_BINDINGS: &str = "// START_DYN_MATERIAL_BINDINGS";
const END_DYN_MATERIAL_BINDINGS: &str = "// END_DYN_MATERIAL_BINDINGS";
const SHADER_DEFAULT_CODE: &str = r#"
#ifdef PREPASS_PIPELINE
#import bevy_pbr::{
  prepass_io::{Vertex, VertexOutput, FragmentOutput},
}
#else
#import bevy_pbr::{
  forward_io::{Vertex, VertexOutput, FragmentOutput},
}
#endif

// START_DYN_MATERIAL_BINDINGS
struct DynUniforms {
  color: vec4<f32>,
  float: f32,
  float2: f32,
  float3: f32,
};
@group({{MATERIAL_BIND_GROUP}}) @binding(100) var<uniform> material_u: DynUniforms;
// END_DYN_MATERIAL_BINDINGS

@fragment
fn fragment(
  v_in: VertexOutput,
  @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
  var out: FragmentOutput;
  out.color = vec4<f32>(material_u.float, material_u.float2, material_u.float3 , 0.0);
  out.color = material_u.color;
  return out;
}
"#;

#[derive(Component)]
pub struct ShaderEditor<const I: usize = 1> {
    name: String,
    show: bool,
    key: KeyCode,
    code: String,
    changed: bool,
    bindings: String,
}

impl<const I: usize> Default for ShaderEditor<I> {
    fn default() -> Self {
        Self {
            name: format!("ShaderEditor I={}", I),
            show: false,
            key: KeyCode::KeyS,
            changed: true, // Force the shader to be compiled at start.
            code: SHADER_DEFAULT_CODE.to_string(),
            bindings: String::new(),
        }
    }
}

impl<const I: usize> ShaderEditor<I> {
    pub fn new(name: String, key: KeyCode) -> Self {
        Self {
            name,
            key,
            ..Default::default()
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) {
        let mut open = self.show;
        egui::Window::new(&self.name)
            .open(&mut open)
            .default_height(700.0)
            .show(ctx, |ui| self.ui(ui));

        self.show = open;
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let Self { code, changed, .. } = self;

        let theme = egui_extras::syntax_highlighting::CodeTheme::from_memory(ui.ctx(), ui.style());
        let mut layouter = |ui: &egui::Ui, buf: &dyn egui::TextBuffer, wrap_width: f32| {
            let mut layout_job = egui_extras::syntax_highlighting::highlight(
                ui.ctx(),
                ui.style(),
                &theme,
                buf.as_str(),
                "rs",
            );
            layout_job.wrap.max_width = wrap_width;
            ui.fonts_mut(|f| f.layout_job(layout_job))
        };

        egui::ScrollArea::vertical().show(ui, |ui| {
            let resp = ui.add(
                egui::TextEdit::multiline(code)
                    .code_editor()
                    .desired_rows(10)
                    .desired_width(f32::INFINITY)
                    .layouter(&mut layouter),
            );
            *changed = resp.changed();
        });
    }

    pub fn recompile(&mut self) -> Option<Shader> {
        if !self.changed {
            return None;
        }
        self.changed = false;
        Some(Shader::from_wgsl(self.code.clone(), ""))
    }

    pub fn update_bindings(&mut self, material: &DynMaterial<I>) {
        let bindings = material.shader_code_bindings("DynUniforms", "material_u");
        if self.bindings == bindings {
            return;
        }
        let start = self
            .code
            .find(START_DYN_MATERIAL_BINDINGS)
            .expect("Could not find START_DYN_MATERIAL_BINDINGS")
            + START_DYN_MATERIAL_BINDINGS.len()
            + 1;
        let end = self
            .code
            .find(END_DYN_MATERIAL_BINDINGS)
            .expect("Could not find END_DYN_MATERIAL_BINDINGS");
        self.code.replace_range(start..end, &bindings);
        self.bindings = bindings;
        self.changed = true;
    }
}

fn shader_editor_mat<const I: usize>(
    input: Res<ButtonInput<KeyCode>>,
    mut editors: Query<(
        &mut ShaderEditor<I>,
        &MeshMaterial3d<StandardDynMaterial<I>>,
    )>,
    mut contexts: EguiContexts,
    mut shaders: ResMut<Assets<Shader>>,
    mut materials: ResMut<Assets<StandardDynMaterial<I>>>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    let ctrl = input.pressed(KeyCode::ControlLeft);

    for (mut editor, material) in editors.iter_mut() {
        if !ctx.wants_keyboard_input() && (ctrl && input.just_pressed(editor.key)) {
            editor.show = !editor.show;
        }
        editor.show(ctx);

        if let Some(shader) = editor.recompile() {
            eprintln!("Recompile shader: {shader:#?}");
            if let Some(mat) = materials.get_mut(&material.0) {
                if let Some(existing) = &mat.extension.shaders.fragment {
                    if let Some(s) = shaders.get_mut(existing) {
                        *s = shader;
                    }
                } else {
                    let handle = add_shader_uuid(&mut shaders, shader);
                    mat.extension.shaders.fragment = Some(handle);
                }
            }
        }
    }

    Ok(())
}

fn update_shader_bindings<const I: usize>(
    mut entities: Query<
        (
            &mut ShaderEditor<I>,
            &MeshMaterial3d<StandardDynMaterial<I>>,
        ),
        Changed<MeshMaterial3d<StandardDynMaterial<I>>>,
    >,
    materials: Res<Assets<StandardDynMaterial<I>>>,
) {
    for (mut editor, material) in entities.iter_mut() {
        if let Some(material) = materials.get(&material.0) {
            editor.update_bindings(&material.extension);
        }
    }
}

/// Create a parent cube with 4 child cubes, each using dynamic materials.
fn create_cube_with_children<const I: usize>(
    commands: &mut Commands,
    translation: Vec3,
    base: &StandardMaterial,
    cube_mesh: &Mesh3d,
    dyn_materials: &mut Assets<StandardDynMaterial<I>>,
    id: usize,
) {
    let (parent_key, child_keys) = if id == 1 {
        (
            KeyCode::KeyS,
            [
                KeyCode::Digit1,
                KeyCode::Digit2,
                KeyCode::Digit3,
                KeyCode::Digit4,
            ],
        )
    } else {
        (
            KeyCode::KeyD,
            [
                KeyCode::Digit5,
                KeyCode::Digit6,
                KeyCode::Digit7,
                KeyCode::Digit8,
            ],
        )
    };

    let material = create_dyn_material(Color::linear_rgba(1.0, 0.0, 0.0, 1.0));
    let mut editor = ShaderEditor::<I>::new(format!("Parent cube {id}, I={I}"), parent_key);
    editor.update_bindings(&material);

    let material = MeshMaterial3d(dyn_materials.add(StandardDynMaterial {
        base: base.clone(),
        extension: material,
    }));
    commands
        .spawn((
            cube_mesh.clone(),
            material.clone(),
            Transform::from_translation(translation),
            Name::new(format!("Parent cube {id}")),
            editor,
        ))
        .with_children(|commands| {
            for (i, child_key) in child_keys.iter().enumerate() {
                let material = create_dyn_material(Color::linear_rgba(1.0, 0.0, 0.0, 1.0));
                let mut editor =
                    ShaderEditor::<I>::new(format!("Child cube {id} {i}, I={I}"), *child_key);
                editor.update_bindings(&material);

                let material = MeshMaterial3d(dyn_materials.add(StandardDynMaterial {
                    base: base.clone(),
                    extension: material,
                }));
                commands.spawn((
                    cube_mesh.clone(),
                    material.clone(),
                    Transform::from_xyz(-1.2 + i as f32 * 0.8, -0.25, 0.7)
                        .with_scale(Vec3::splat(0.5)),
                    Name::new(format!("Child cube {id} {i}")),
                    editor,
                ));
            }
        });
}

/// set up a simple 3D scene
fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut dyn_materials: ResMut<Assets<StandardDynMaterial>>,
    mut dyn_materials2: ResMut<Assets<StandardDynMaterial2>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
) {
    // circular base
    commands.spawn((
        Mesh3d(meshes.add(Circle::new(4.0))),
        MeshMaterial3d(materials.add(Color::WHITE)),
        Transform::from_xyz(0.0, -0.5, 1.0)
            .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
    ));
    let cube = Mesh3d(
        meshes.add(
            Mesh::from(Cuboid::from_length(1.0))
                .with_generated_tangents()
                .unwrap(),
        ),
    );
    let base = StandardMaterial {
        base_color_texture: Some(asset_server.load("textures/1024x1024_test.png")),
        ..default()
    };
    // Parent cube with material 1.
    create_cube_with_children(
        &mut commands,
        Vec3::new(-1.0, 0.0, -1.0),
        &base,
        &cube,
        &mut dyn_materials,
        1,
    );

    // Parent cube with material 2.
    create_cube_with_children(
        &mut commands,
        Vec3::new(1.0, 0.0, 0.8),
        &base,
        &cube,
        &mut dyn_materials2,
        2,
    );

    // light
    commands.spawn((
        PointLight {
            intensity: 1500.0,
            shadows_enabled: true,
            ..default()
        },
        Transform::from_xyz(4.0, 8.0, 4.0),
    ));

    // camera
    let mut cam = commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(5.0, 0.0, 0.0).looking_at(Vec3::new(0., 0., 0.), Vec3::Y),
        DistanceFog {
            color: Color::srgba(0.25, 0.25, 0.25, 1.0),
            falloff: FogFalloff::Linear {
                start: 5.0,
                end: 20.0,
            },
            ..default()
        },
    ));

    cam.insert(bevy_panorbit_camera::PanOrbitCamera {
        focus: Vec3::new(0.0, 0.0, 0.0),
        radius: Some(5.0),
        yaw: Some(0.00),
        pitch: Some(0.0),
        ..default()
    });
    cam.insert(Name::new("Camera"));
}
