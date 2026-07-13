//! # 城池系统函数模块
//!
//! 实现城池的交互和管理系统函数。

use bevy::prelude::*;

use crate::city::manager::{CityManagerResource, CityOwner};
use crate::game::state::AppState;
use crate::hex::coordinates::HexCoord;
use crate::map::data::{CellType, GameMapResource};
use crate::render::hex_mesh::HexEntity;
use crate::render::materials::SharedMaterials;
use crate::render::systems::{update_cells_render, update_single_cell_render};
use crate::ui::systems::{DrawMode, UiState};

pub fn handle_hex_click(
    mut reader: MessageReader<crate::game::events::HexClickEvent>,
    app_state: Res<AppState>,
    mut ui_state: ResMut<UiState>,
    mut map_resource: ResMut<GameMapResource>,
    mut city_manager_resource: ResMut<CityManagerResource>,
    mut query: Query<(
        &HexEntity,
        &mut bevy::sprite_render::MeshMaterial2d<ColorMaterial>,
    )>,
    shared_materials: Res<SharedMaterials>,
) {
    if !app_state.is_drawing_mode() {
        return;
    }

    for event in reader.read() {
        if event.is_city {
            if let Some(city) = city_manager_resource.manager.get_city_at(&event.coord) {
                info!("点击城池中心: coord={:?}, city_id={}", event.coord, city.id);
                ui_state.selected_city_id = Some(city.id);
                continue;
            } else if let Some(city) = city_manager_resource.manager.get_city_at_area(&event.coord)
                && ui_state.draw_mode != DrawMode::ResetCell
            {
                info!("点击城池区域: coord={:?}, city_id={}", event.coord, city.id);
                ui_state.selected_city_id = Some(city.id);
                continue;
            }
        }

        match ui_state.draw_mode {
            DrawMode::AddPlayerCity => {
                if let Some(city_id) = city_manager_resource.manager.add_city(
                    CityOwner::Player,
                    event.coord,
                    app_state.max_expansion_radius(),
                ) {
                    info!("添加玩家城池: coord={:?}, city_id={}", event.coord, city_id);
                    map_resource
                        .map
                        .set_cell_type(&event.coord, CellType::CityCenter);
                    map_resource.map.set_city_id(&event.coord, Some(city_id));
                    update_single_cell_render(
                        &mut query,
                        &event.coord,
                        &map_resource.map,
                        &city_manager_resource.manager,
                        &shared_materials,
                    );
                } else {
                    warn!("添加玩家城池失败(距离不足): coord={:?}", event.coord);
                }
            }
            DrawMode::AddEnemyCity => {
                if let Some(city_id) = city_manager_resource.manager.add_city(
                    CityOwner::Enemy,
                    event.coord,
                    app_state.max_expansion_radius(),
                ) {
                    info!("添加敌方城池: coord={:?}, city_id={}", event.coord, city_id);
                    map_resource
                        .map
                        .set_cell_type(&event.coord, CellType::CityCenter);
                    map_resource.map.set_city_id(&event.coord, Some(city_id));
                    update_single_cell_render(
                        &mut query,
                        &event.coord,
                        &map_resource.map,
                        &city_manager_resource.manager,
                        &shared_materials,
                    );
                } else {
                    warn!("添加敌方城池失败(距离不足): coord={:?}", event.coord);
                }
            }
            DrawMode::AddMountain => {
                if !map_resource.map.is_city_center(&event.coord) {
                    info!("添加山脉: coord={:?}", event.coord);
                    map_resource.map.set_mountain(&event.coord, true);
                    update_single_cell_render(
                        &mut query,
                        &event.coord,
                        &map_resource.map,
                        &city_manager_resource.manager,
                        &shared_materials,
                    );
                } else {
                    warn!("无法在城池中心添加山脉: coord={:?}", event.coord);
                }
            }
            DrawMode::ExpandCityArea => {
                if let Some(city_id) = ui_state.selected_city_id {
                    if let Some(city) = city_manager_resource.manager.get_city_mut(city_id) {
                        if city.can_expand_to(&event.coord, &map_resource.map) {
                            info!(
                                "扩展城池区域: city_id={}, coord={:?}, cost={}",
                                city_id,
                                event.coord,
                                city.expansion_cost()
                            );
                            city.expand_to(&event.coord);
                            map_resource
                                .map
                                .set_cell_type(&event.coord, CellType::CityArea);
                            map_resource.map.set_city_id(&event.coord, Some(city_id));
                            update_single_cell_render(
                                &mut query,
                                &event.coord,
                                &map_resource.map,
                                &city_manager_resource.manager,
                                &shared_materials,
                            );
                        } else {
                            warn!(
                                "扩展城池区域失败: city_id={}, coord={:?}",
                                city_id, event.coord
                            );
                        }
                    }
                } else {
                    warn!("未选中城池，无法扩展区域");
                }
            }
            DrawMode::ResetCell => {
                info!("重置地块: coord={:?}", event.coord);
                city_manager_resource.manager.remove_area_cell(&event.coord);
                map_resource.map.reset_cell(&event.coord);
                update_single_cell_render(
                    &mut query,
                    &event.coord,
                    &map_resource.map,
                    &city_manager_resource.manager,
                    &shared_materials,
                );
            }
        }
    }
}

pub fn handle_delete_city(
    mut reader: MessageReader<crate::game::events::DeleteCityEvent>,
    mut city_manager_resource: ResMut<CityManagerResource>,
    mut map_resource: ResMut<GameMapResource>,
    mut query: Query<(
        &HexEntity,
        &mut bevy::sprite_render::MeshMaterial2d<ColorMaterial>,
    )>,
    shared_materials: Res<SharedMaterials>,
) {
    for event in reader.read() {
        info!("删除城池: city_id={}", event.city_id);
        let area_coords: Vec<HexCoord> = city_manager_resource
            .manager
            .get_city(event.city_id)
            .map(|c| c.area.iter().cloned().collect())
            .unwrap_or_default();
        city_manager_resource.manager.remove_city(event.city_id);
        for coord in &area_coords {
            map_resource.map.reset_cell(coord);
        }
        update_cells_render(
            &mut query,
            &area_coords,
            &map_resource.map,
            &city_manager_resource.manager,
            &shared_materials,
        );
    }
}
