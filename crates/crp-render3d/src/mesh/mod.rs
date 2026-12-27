pub mod cassette_mesh;
pub mod obj_export;

use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
pub struct Vertex3D {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
}

impl Vertex3D {
    pub const fn new(pos: [f32; 3], normal: [f32; 3], uv: [f32; 2]) -> Self {
        Self { pos, normal, uv }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextureSlot {
    None,
    LabelA,
    LabelB,
    WindowGlass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DynamicTransform {
    Static,
    LeftSpool,
    RightSpool,
    LeftRoller,
    RightRoller,
}

#[derive(Debug, Clone)]
pub struct Material3D {
    pub name: String,
    pub color: [f32; 4],
    pub ks: f32,
    pub shininess: f32,
    pub fresnel: f32,
    pub metallic: f32,
    pub texture: TextureSlot,
}

impl Material3D {
    pub fn new(
        name: impl Into<String>,
        rgb: [f32; 3],
        alpha: f32,
        ks: f32,
        shininess: f32,
        fresnel: f32,
        metallic: f32,
    ) -> Self {
        Self {
            name: name.into(),
            color: [rgb[0], rgb[1], rgb[2], alpha],
            ks,
            shininess,
            fresnel,
            metallic,
            texture: TextureSlot::None,
        }
    }

    pub fn with_texture(mut self, slot: TextureSlot) -> Self {
        self.texture = slot;
        self
    }

    pub fn is_translucent(&self) -> bool {
        self.color[3] < 0.995 || self.texture == TextureSlot::WindowGlass
    }
}

#[derive(Debug, Clone)]
pub struct MeshPart {
    pub name: String,
    pub material: Material3D,
    pub transform: DynamicTransform,
    /// If true, rendered in Pass 0 (back wall) + Pass 2 (front wall).
    pub is_shell_translucent: bool,
    pub vertices: Vec<Vertex3D>,
    pub indices: Vec<u32>,
}

impl MeshPart {
    pub fn new(
        name: impl Into<String>,
        material: Material3D,
        transform: DynamicTransform,
        is_shell_translucent: bool,
    ) -> Self {
        Self {
            name: name.into(),
            material,
            transform,
            is_shell_translucent,
            vertices: Vec::new(),
            indices: Vec::new(),
        }
    }

    pub fn add_tri(&mut self, a: Vertex3D, b: Vertex3D, c: Vertex3D) {
        let base = self.vertices.len() as u32;
        self.vertices.push(a);
        self.vertices.push(b);
        self.vertices.push(c);
        self.indices.extend_from_slice(&[base, base + 1, base + 2]);
    }

    pub fn add_quad(&mut self, a: Vertex3D, b: Vertex3D, c: Vertex3D, d: Vertex3D) {
        let base = self.vertices.len() as u32;
        self.vertices.extend_from_slice(&[a, b, c, d]);
        self.indices
            .extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
}

#[derive(Debug, Clone, Default)]
pub struct Mesh3D {
    pub parts: Vec<MeshPart>,
}

impl Mesh3D {
    pub fn add_part(&mut self, part: MeshPart) -> usize {
        self.parts.push(part);
        self.parts.len() - 1
    }
}
