//! # 渲染模块
//!
//! 实现六边形网格的渲染功能，包括网格创建和坐标转换。
//!
//! ## 核心功能
//! - 创建六边形填充网格（用于地块渲染）
//! - 创建六边形轮廓网格（用于边框渲染）
//! - 创建边界线网格（用于显示搜索边界）
//! - 六边形坐标到 Bevy Transform 的转换

use bevy::{prelude::*, render::mesh::Indices};

use crate::hex::HexCoord;

/// 城池高亮类型枚举
#[derive(Component, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HighlightType {
    StartCity,
    TargetCity,
}

/// 六边形实体组件 - 将游戏实体与六边形坐标关联
#[derive(Component)]
pub struct HexEntity {
    pub coord: HexCoord,
}

/// 创建六边形填充网格
/// 
/// **网格结构**：
/// - 中心点（索引0）+ 6个顶点（索引1-6）
/// - 由6个三角形组成，每个三角形共享中心点
/// - 使用 TriangleList 拓扑结构
/// 
/// 参数：
/// - size: 六边形的大小（顶点到中心的距离）
/// 
/// **性能优化**：所有地块共享同一个 mesh（通过 clone），避免重复创建网格数据。
pub fn create_hex_mesh(size: f32) -> Mesh {
    let mut positions = Vec::new();
    let mut uv = Vec::new();
    let mut indices = Vec::new();

    // 添加中心点（UV 坐标为 [0.5, 0.5]）
    let center = [0.0, 0.0, 0.0];
    positions.push(center);
    uv.push([0.5, 0.5]);

    // 添加6个顶点（按顺时针方向排列）
    for i in 0..6 {
        let angle = (std::f32::consts::PI / 3.0) * i as f32;
        let x = size * angle.cos();
        let y = size * angle.sin();
        positions.push([x, y, 0.0]);
        uv.push([(x / size + 1.0) / 2.0, (y / size + 1.0) / 2.0]);
    }

    // 创建6个三角形的索引（每个三角形由中心点和两个相邻顶点组成）
    for i in 0..6 {
        indices.push(0);
        indices.push(i + 1);
        indices.push(((i + 1) % 6) + 1);
    }

    // 创建 Bevy Mesh 对象
    let mut mesh = Mesh::new(
        bevy::render::render_resource::PrimitiveTopology::TriangleList,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_indices(Indices::U32(indices));

    mesh
}

/// 创建六边形轮廓网格
/// 
/// **网格结构**：
/// - 7个顶点（6个顶点 + 第7个顶点与第1个顶点重合，形成闭合轮廓）
/// - 使用 LineStrip 拓扑结构
/// - z = 0.01，在填充网格之上
/// 
/// 参数：
/// - size: 六边形的大小（顶点到中心的距离）
/// 
/// **注意**：size 使用 0.98 * 原始大小，避免与填充网格重叠产生视觉闪烁。
pub fn create_hex_outline_mesh(size: f32) -> Mesh {
    let mut positions = Vec::new();

    // 添加6个顶点 + 第7个顶点（与第1个重合，形成闭合轮廓）
    for i in 0..=6 {
        let angle = (std::f32::consts::PI / 3.0) * i as f32;
        let x = size * angle.cos();
        let y = size * angle.sin();
        positions.push([x, y, 0.01]);
    }

    // 创建 Bevy Mesh 对象（使用 LineStrip 拓扑）
    let mut mesh = Mesh::new(
        bevy::render::render_resource::PrimitiveTopology::LineStrip,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);

    mesh
}

/// 创建边界线网格
/// 
/// 根据一系列像素坐标点创建连续的线条，用于显示搜索边界或路径。
/// 
/// 参数：
/// - points: 像素坐标点序列
/// 
/// z = 0.02，在六边形轮廓之上。
pub fn create_boundary_line_mesh(points: &[(f32, f32)]) -> Mesh {
    let positions: Vec<[f32; 3]> = points.iter().map(|(x, y)| [*x, *y, 0.02]).collect();

    let mut mesh = Mesh::new(
        bevy::render::render_resource::PrimitiveTopology::LineStrip,
        bevy::asset::RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);

    mesh
}

/// 将六边形坐标转换为 Bevy Transform
/// 
/// 参数：
/// - coord: 六边形坐标
/// - size: 六边形大小（用于坐标转换）
/// - z_offset: z 轴偏移（用于控制渲染层级）
pub fn hex_to_transform(coord: &HexCoord, size: f32, z_offset: f32) -> Transform {
    let (x, y) = coord.to_pixel(size);
    Transform::from_xyz(x, y, z_offset)
}
