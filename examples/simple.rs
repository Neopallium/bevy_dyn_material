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

    app.add_plugins(DynMaterialPlugin)
        .add_plugins(
            bevy_inspector_egui::quick::WorldInspectorPlugin::default()
                .run_if(input_toggle_active(false, KeyCode::Escape)),
        )
        .init_resource::<ShaderEditor>()
        .add_plugins(bevy_panorbit_camera::PanOrbitCameraPlugin)
        .add_systems(Startup, setup)
        .add_systems(EguiPrimaryContextPass, edit_shader)
        .add_systems(Update, handle_quit);

    app.run();
}

fn handle_quit(input: Res<ButtonInput<KeyCode>>, mut exit: MessageWriter<AppExit>) {
    if input.pressed(KeyCode::KeyQ) {
        exit.write(AppExit::Success);
    }
}

#[derive(Resource)]
pub struct ShaderEditor {
    code: String,
    changed: bool,
    pub material: DynMaterial,
}

impl Default for ShaderEditor {
    fn default() -> Self {
        let mut material = DynMaterial::default();
        // Set some values in the dynamic material.
        material.push_value("float".to_string(), DynMaterialValue::Float(0.5));
        material.push_value("float2".to_string(), DynMaterialValue::Float(0.2));
        material.push_value(
            "color".to_string(),
            DynMaterialValue::Color(Color::linear_rgba(1.0, 0.0, 0.0, 1.0)),
        );
        material.push_value("float3".to_string(), DynMaterialValue::Float(0.1));

        let bindings = material.shader_code_bindings("DynUniforms", "material_u");

        let mut code = String::new();
        code.push_str(
            r#"
#ifdef PREPASS_PIPELINE
#import bevy_pbr::{
  prepass_io::{Vertex, VertexOutput, FragmentOutput},
}
#else
#import bevy_pbr::{
  forward_io::{Vertex, VertexOutput, FragmentOutput},
}
#endif

"#,
        );
        code.push_str(&bindings);
        code.push_str(
            r#"

@fragment
fn fragment(
  v_in: VertexOutput,
  @builtin(front_facing) is_front: bool,
) -> FragmentOutput {
  var out: FragmentOutput;
  out.color = vec4<f32>(material_u.float, material_u.float2, material_u.float3 , 0.0);
  out.color = material_u.color;
  return out;
}"#,
        );

        Self {
            changed: false, //true,
            material,
            code,
        }
    }
}

impl ShaderEditor {
    pub fn show(&mut self, ctx: &egui::Context, open: &mut bool) {
        egui::Window::new("Shader editor")
            .open(open)
            .default_height(500.0)
            .show(ctx, |ui| self.ui(ui));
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
}

fn edit_shader(
    input: Res<ButtonInput<KeyCode>>,
    mut show_editor: Local<bool>,
    mut editor: ResMut<ShaderEditor>,
    mut contexts: EguiContexts,
    mut shaders: ResMut<Assets<Shader>>,
    mut materials: ResMut<Assets<StandardDynMaterial>>,
) -> Result {
    let ctx = contexts.ctx_mut()?;
    if !ctx.wants_keyboard_input() && input.just_pressed(KeyCode::KeyS) {
        *show_editor = !*show_editor;
    }
    editor.show(ctx, &mut show_editor);

    if let Some(shader) = editor.recompile() {
        eprintln!("Recompile shader: {shader:#?}");
        let shader = shaders.add(shader);
        for (_, mat) in materials.iter_mut() {
            mat.extension.shaders.fragment = Some(shader.clone());
        }
    }

    Ok(())
}

/// set up a simple 3D scene
fn setup(
    mut commands: Commands,
    editor: Res<ShaderEditor>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut dyn_materials: ResMut<Assets<StandardDynMaterial>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    asset_server: Res<AssetServer>,
) {
    let dyn_material = editor.material.clone();

    // circular base
    commands.spawn((
        Mesh3d(meshes.add(Circle::new(4.0))),
        MeshMaterial3d(materials.add(Color::WHITE)),
        Transform::from_xyz(0.0, -0.5, 1.0)
            .with_rotation(Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2)),
    ));
    let mat1 = MeshMaterial3d(dyn_materials.add(StandardDynMaterial {
        base: StandardMaterial {
            base_color_texture: Some(asset_server.load("textures/1024x1024_test.png")),
            ..default()
        },
        extension: dyn_material,
    }));
    let cube = Mesh3d(
        meshes.add(
            Mesh::from(Cuboid::from_length(1.0))
                .with_generated_tangents()
                .unwrap(),
        ),
    );
    // back cube
    commands.spawn((
        cube.clone(),
        mat1.clone(),
        Transform::from_xyz(-1.0, 0.0, -1.0),
        Name::new("Back cube"),
    ));
    // front cube
    commands.spawn((
        cube.clone(),
        mat1.clone(),
        Transform::from_xyz(1.0, 0.0, 0.8),
        Name::new("Front cube"),
    ));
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
