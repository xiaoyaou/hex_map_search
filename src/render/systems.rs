//! # 渲染系统模块
//!
//! 实现地图渲染和颜色更新的系统函数。

use bevy::prelude::*;
use bevy::sprite_render::ColorMaterial;
use std::collections::{HashMap, HashSet};

use crate::city::manager::{CityManager, CityOwner};
use crate::game::state::AppState;
use crate::hex::coordinates::HexCoord;
use crate::map::data::{CellType, GameMap};
use crate::render::colors::{COLOR_OUTLINE, COLOR_START_CITY, COLOR_TARGET_CITY};
use crate::render::hex_mesh::{HexEntity, HighlightType, create_hex_mesh, create_hex_outline_mesh};
use crate::render::materials::SharedMaterials;
use crate::search::interface::SearchVisualizationState;
use crate::ui::systems::UiState;

/// 渲染地图 - 创建所有六边形地块的渲染实体
///
/// 为地图中的每个六边形坐标创建两个实体：
/// 1. 六边形填充实体（存储六边形坐标组件，用于后续颜色更新）
/// 2. 六边形轮廓实体（在填充之上，增加视觉清晰度）
///
/// **性能优化**：所有地块共享同一个 mesh（通过 clone），避免重复创建网格数据。
pub fn render_map(
    commands: &mut Commands,
    meshes: &mut ResMut<Assets<Mesh>>,
    materials: &mut ResMut<Assets<ColorMaterial>>,
    shared_materials: &SharedMaterials,
    _map: &GameMap,
    grid: &crate::hex::coordinates::HexGrid,
    hex_size: f32,
) {
    let hex_mesh = meshes.add(create_hex_mesh(hex_size));
    let outline_mesh = meshes.add(create_hex_outline_mesh(hex_size * 0.98));
    let outline_material = materials.add(ColorMaterial::from(COLOR_OUTLINE));

    for coord in grid.hexes() {
        let (x, y) = coord.to_pixel(hex_size);

        commands.spawn((
            Mesh2d(hex_mesh.clone()),
            bevy::sprite_render::MeshMaterial2d(shared_materials.empty.clone()),
            Transform::from_xyz(x, y, 0.0),
            HexEntity { coord: *coord },
        ));

        commands.spawn((
            Mesh2d(outline_mesh.clone()),
            bevy::sprite_render::MeshMaterial2d(outline_material.clone()),
            Transform::from_xyz(x, y, 0.01),
        ));
    }
}

/// 获取地块材质句柄 - 根据地块类型和城池归属返回对应的渲染材质
pub fn cell_material(
    coord: &HexCoord,
    map: &GameMap,
    city_manager: &CityManager,
    shared_materials: &SharedMaterials,
) -> Handle<ColorMaterial> {
    match map.get_cell(coord) {
        Some(cell) => match cell.cell_type {
            CellType::Empty => shared_materials.empty.clone(),
            CellType::Mountain => shared_materials.mountain.clone(),
            CellType::CityCenter => {
                if let Some(city_id) = cell.city_id {
                    if let Some(city) = city_manager.get_city(city_id) {
                        if city.owner == CityOwner::Player {
                            shared_materials.player_city_center.clone()
                        } else {
                            shared_materials.enemy_city_center.clone()
                        }
                    } else {
                        shared_materials.empty.clone()
                    }
                } else {
                    shared_materials.empty.clone()
                }
            }
            CellType::CityArea => {
                if let Some(city_id) = cell.city_id {
                    if let Some(city) = city_manager.get_city(city_id) {
                        if city.owner == CityOwner::Player {
                            shared_materials.player_city_area.clone()
                        } else {
                            shared_materials.enemy_city_area.clone()
                        }
                    } else {
                        shared_materials.empty.clone()
                    }
                } else {
                    shared_materials.empty.clone()
                }
            }
        },
        None => shared_materials.empty.clone(),
    }
}

/// 更新单个地块的渲染材质 - 通过切换材质句柄实现批处理优化
///
/// **性能关键点**：
/// 1. 使用共享材质句柄而非每个实体独立材质
/// 2. 相同材质的实体可以被 GPU 批处理为单个绘制调用
/// 3. 找到目标地块后立即返回，不遍历所有实体
pub fn update_single_cell_render(
    query: &mut Query<(
        &HexEntity,
        &mut bevy::sprite_render::MeshMaterial2d<ColorMaterial>,
    )>,
    coord: &HexCoord,
    map: &GameMap,
    city_manager: &CityManager,
    shared_materials: &SharedMaterials,
) {
    for (hex_entity, mut material_component) in query.iter_mut() {
        if &hex_entity.coord != coord {
            continue;
        }
        let target_material = cell_material(coord, map, city_manager, shared_materials);
        if material_component.0 != target_material {
            material_component.0 = target_material;
        }
        return;
    }
}

/// 批量更新多个地块的渲染材质
///
/// 使用 HashSet 优化查找，只更新指定的坐标集合。
/// 适用于删除城池等需要更新多个地块的场景。
pub fn update_cells_render(
    query: &mut Query<(
        &HexEntity,
        &mut bevy::sprite_render::MeshMaterial2d<ColorMaterial>,
    )>,
    coords: &[HexCoord],
    map: &GameMap,
    city_manager: &CityManager,
    shared_materials: &SharedMaterials,
) {
    let mut remaining: HashSet<&HexCoord> = coords.iter().collect();
    for (hex_entity, mut material_component) in query.iter_mut() {
        if remaining.is_empty() {
            break;
        }
        if !remaining.contains(&hex_entity.coord) {
            continue;
        }
        let target_material = cell_material(&hex_entity.coord, map, city_manager, shared_materials);
        if material_component.0 != target_material {
            material_component.0 = target_material;
        }
        remaining.remove(&hex_entity.coord);
    }
}

/// 全量更新地图渲染（性能开销大，仅在必要时使用）
///
/// 遍历所有地块并更新材质，适用于搜索重置等需要恢复完整地图状态的场景。
/// **注意**：尽可能使用 `update_single_cell_render` 或 `update_cells_render` 替代。
pub fn update_map_render(
    query: &mut Query<(
        &HexEntity,
        &mut bevy::sprite_render::MeshMaterial2d<ColorMaterial>,
    )>,
    map: &GameMap,
    city_manager: &CityManager,
    shared_materials: &SharedMaterials,
) {
    for (hex_entity, mut material_component) in query.iter_mut() {
        let target_material = cell_material(&hex_entity.coord, map, city_manager, shared_materials);
        if material_component.0 != target_material {
            material_component.0 = target_material;
        }
    }
}

/// 更新搜索过程的渲染状态
pub fn update_search_render(
    query: &mut Query<(
        &HexEntity,
        &mut bevy::sprite_render::MeshMaterial2d<ColorMaterial>,
    )>,
    state: &SearchVisualizationState,
    map: &GameMap,
    city_manager: &CityManager,
    shared_materials: &SharedMaterials,
) {
    let expansion_coords: HashSet<&HexCoord> = state.expansions.iter().map(|e| &e.coord).collect();

    for (hex_entity, mut material_component) in query.iter_mut() {
        let coord = &hex_entity.coord;

        let target_material = if state.initial_city_coords.contains(coord) {
            cell_material(coord, map, city_manager, shared_materials)
        } else if state.is_complete && expansion_coords.contains(coord) {
            shared_materials.path.clone()
        } else if expansion_coords.contains(coord) {
            shared_materials.expanded.clone()
        } else if state.frontier.contains(coord) {
            shared_materials.frontier.clone()
        } else if state.visited.contains(coord) {
            shared_materials.visited.clone()
        } else {
            cell_material(coord, map, city_manager, shared_materials)
        };

        if material_component.0 != target_material {
            material_component.0 = target_material;
        }
    }
}

/// 更新城池高亮（边界光晕）
pub fn update_city_highlights(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    app_state: Res<AppState>,
    ui_state: Res<UiState>,
    city_manager_resource: Res<crate::city::manager::CityManagerResource>,
    existing_highlights: Query<(Entity, &HighlightType)>,
) {
    if !app_state.is_search_mode() {
        for (entity, _) in existing_highlights.iter() {
            commands.entity(entity).despawn();
        }
        return;
    }

    let hex_size = app_state.hex_size();

    let mut current_highlights = HashMap::new();

    if let Some(start_id) = ui_state.search_start_city_id
        && let Some(city) = city_manager_resource.manager.get_city(start_id)
    {
        current_highlights.insert(city.center, HighlightType::StartCity);
    }

    if let Some(target_id) = ui_state.search_target_city_id
        && let Some(city) = city_manager_resource.manager.get_city(target_id)
    {
        current_highlights.insert(city.center, HighlightType::TargetCity);
    }

    for (entity, _) in existing_highlights.iter() {
        commands.entity(entity).despawn();
    }

    for (coord, highlight_type) in current_highlights.iter() {
        let (x, y) = coord.to_pixel(hex_size);

        let color = match highlight_type {
            HighlightType::StartCity => COLOR_START_CITY,
            HighlightType::TargetCity => COLOR_TARGET_CITY,
        };

        let glow_mesh = meshes.add(create_hex_outline_mesh(hex_size * 1.1));
        let glow_material = materials.add(ColorMaterial::from(color));

        commands.spawn((
            Mesh2d(glow_mesh),
            bevy::sprite_render::MeshMaterial2d(glow_material),
            Transform::from_xyz(x, y, 0.05),
            *highlight_type,
        ));
    }
}
