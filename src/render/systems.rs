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
use crate::render::colors::{
    COLOR_EMPTY, COLOR_ENEMY_CITY_AREA, COLOR_ENEMY_CITY_CENTER, COLOR_EXPANDED, COLOR_FRONTIER,
    COLOR_MOUNTAIN, COLOR_OUTLINE, COLOR_PATH, COLOR_PLAYER_CITY_AREA, COLOR_PLAYER_CITY_CENTER,
    COLOR_START_CITY, COLOR_TARGET_CITY, COLOR_VISITED,
};
use crate::render::hex_mesh::{HexEntity, HighlightType, create_hex_mesh, create_hex_outline_mesh};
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
            bevy::sprite_render::MeshMaterial2d(materials.add(ColorMaterial::from(COLOR_EMPTY))),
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

/// 获取地块颜色 - 根据地块类型和城池归属返回对应的渲染颜色
///
/// 颜色映射规则：
/// - Empty（空白）：COLOR_EMPTY
/// - Mountain（山脉）：COLOR_MOUNTAIN
/// - CityCenter（城池中心）：根据所有者返回玩家/敌方城池中心颜色
/// - CityArea（城池区域）：根据所有者返回玩家/敌方城池区域颜色
pub fn cell_color(coord: &HexCoord, map: &GameMap, city_manager: &CityManager) -> Color {
    match map.get_cell(coord) {
        Some(cell) => match cell.cell_type {
            CellType::Empty => COLOR_EMPTY,
            CellType::Mountain => COLOR_MOUNTAIN,
            CellType::CityCenter => {
                if let Some(city_id) = cell.city_id {
                    if let Some(city) = city_manager.get_city(city_id) {
                        if city.owner == CityOwner::Player {
                            COLOR_PLAYER_CITY_CENTER
                        } else {
                            COLOR_ENEMY_CITY_CENTER
                        }
                    } else {
                        COLOR_EMPTY
                    }
                } else {
                    COLOR_EMPTY
                }
            }
            CellType::CityArea => {
                if let Some(city_id) = cell.city_id {
                    if let Some(city) = city_manager.get_city(city_id) {
                        if city.owner == CityOwner::Player {
                            COLOR_PLAYER_CITY_AREA
                        } else {
                            COLOR_ENEMY_CITY_AREA
                        }
                    } else {
                        COLOR_EMPTY
                    }
                } else {
                    COLOR_EMPTY
                }
            }
        },
        None => COLOR_EMPTY,
    }
}

/// 更新单个地块的渲染颜色 - 性能优化的核心函数
///
/// **性能关键点**：
/// 1. 使用 `query.iter()` 而非 `iter_mut()`，避免标记 MeshMaterial2d 组件为已更改
/// 2. 先用 `materials.get()` 读取当前颜色，只有颜色变化时才调用 `get_mut()`
/// 3. 找到目标地块后立即返回，不遍历所有实体
pub fn update_single_cell_render(
    query: &Query<(
        &HexEntity,
        &bevy::sprite_render::MeshMaterial2d<ColorMaterial>,
    )>,
    materials: &mut ResMut<Assets<ColorMaterial>>,
    coord: &HexCoord,
    map: &GameMap,
    city_manager: &CityManager,
) {
    for (hex_entity, material_component) in query.iter() {
        if &hex_entity.coord != coord {
            continue;
        }
        let color = cell_color(coord, map, city_manager);
        if let Some(material) = materials.get(&material_component.0)
            && material.color != color
            && let Some(mut material) = materials.get_mut(&material_component.0)
        {
            material.color = color;
        }
        return;
    }
}

/// 批量更新多个地块的渲染颜色
///
/// 使用 HashSet 优化查找，只更新指定的坐标集合。
/// 适用于删除城池等需要更新多个地块的场景。
pub fn update_cells_render(
    query: &Query<(
        &HexEntity,
        &bevy::sprite_render::MeshMaterial2d<ColorMaterial>,
    )>,
    materials: &mut ResMut<Assets<ColorMaterial>>,
    coords: &[HexCoord],
    map: &GameMap,
    city_manager: &CityManager,
) {
    let mut remaining: HashSet<&HexCoord> = coords.iter().collect();
    for (hex_entity, material_component) in query.iter() {
        if remaining.is_empty() {
            break;
        }
        if !remaining.contains(&hex_entity.coord) {
            continue;
        }
        let color = cell_color(&hex_entity.coord, map, city_manager);
        if let Some(material) = materials.get(&material_component.0)
            && material.color != color
            && let Some(mut material) = materials.get_mut(&material_component.0)
        {
            material.color = color;
        }
        remaining.remove(&hex_entity.coord);
    }
}

/// 全量更新地图渲染（性能开销大，仅在必要时使用）
///
/// 遍历所有地块并更新颜色，适用于搜索重置等需要恢复完整地图状态的场景。
/// **注意**：尽可能使用 `update_single_cell_render` 或 `update_cells_render` 替代。
pub fn update_map_render(
    query: &Query<(
        &HexEntity,
        &bevy::sprite_render::MeshMaterial2d<ColorMaterial>,
    )>,
    materials: &mut ResMut<Assets<ColorMaterial>>,
    map: &GameMap,
    city_manager: &CityManager,
) {
    for (hex_entity, material_component) in query.iter() {
        let color = cell_color(&hex_entity.coord, map, city_manager);
        if let Some(material) = materials.get(&material_component.0)
            && material.color != color
            && let Some(mut material) = materials.get_mut(&material_component.0)
        {
            material.color = color;
        }
    }
}

/// 更新搜索过程的渲染状态
pub fn update_search_render(
    query: &Query<(
        &HexEntity,
        &bevy::sprite_render::MeshMaterial2d<ColorMaterial>,
    )>,
    materials: &mut ResMut<Assets<ColorMaterial>>,
    state: &SearchVisualizationState,
    map: &GameMap,
    city_manager: &CityManager,
) {
    let expansion_coords: HashSet<&HexCoord> = state.expansions.iter().map(|e| &e.coord).collect();

    for (hex_entity, material_component) in query.iter() {
        let coord = &hex_entity.coord;

        let color = if state.initial_city_coords.contains(coord) {
            cell_color(coord, map, city_manager)
        } else if state.is_complete && expansion_coords.contains(coord) {
            COLOR_PATH
        } else if expansion_coords.contains(coord) {
            COLOR_EXPANDED
        } else if state.frontier.contains(coord) {
            COLOR_FRONTIER
        } else if state.visited.contains(coord) {
            COLOR_VISITED
        } else {
            cell_color(coord, map, city_manager)
        };

        if let Some(material) = materials.get(&material_component.0)
            && material.color != color
            && let Some(mut material) = materials.get_mut(&material_component.0)
        {
            material.color = color;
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
