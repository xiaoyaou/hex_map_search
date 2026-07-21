//! # 游戏系统函数模块
//!
//! 实现游戏模式切换、地图保存加载等核心系统函数。

use bevy::prelude::*;
use bevy::render::mesh::Mesh;
use bevy::sprite_render::ColorMaterial;
use serde_json;
use std::fs;

use crate::city::manager::{City, CityManager, CityManagerResource};
use crate::game::state::{AppState, GameMode};
use crate::hex::coordinates::HexGrid;
use crate::map::data::{CitySaveData, GameMap, GameMapResource, SaveData};
use crate::render::hex_mesh::HexEntity;
use crate::render::materials::SharedMaterials;
use crate::render::systems::render_map;
use crate::search::interface::SearchResource;

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    app_state: Res<AppState>,
) {
    let grid = HexGrid::new(app_state.map_radius(), app_state.hex_size());
    let map = GameMap::new(app_state.map_radius());
    let city_manager = CityManager::new(app_state.min_city_distance());

    commands.insert_resource(GameMapResource {
        map: map.clone(),
        grid: grid.clone(),
    });
    commands.insert_resource(CityManagerResource {
        manager: city_manager,
    });

    let shared_materials = SharedMaterials::init(&mut materials);
    commands.insert_resource(shared_materials.clone());

    commands.spawn(Camera2d);

    render_map(
        &mut commands,
        &mut meshes,
        &mut materials,
        &shared_materials,
        &map,
        &grid,
        app_state.hex_size(),
    );
}

/// 处理模式切换事件
///
/// 切换游戏模式（绘制/搜索），并清除搜索状态。
/// 搜索算法的初始化由 `handle_search_init` 系统负责，在用户选择起始/目标城池后自动触发。
pub fn handle_switch_mode(
    mut reader: MessageReader<crate::game::events::SwitchModeEvent>,
    mut app_state: ResMut<AppState>,
    mut search_resource: ResMut<SearchResource>,
) {
    for event in reader.read() {
        if event.to_search {
            info!("切换到搜索模式");
            app_state.set_mode(GameMode::Search);
            search_resource.search = None;
            search_resource.auto_search = false;
        } else {
            info!("切换到绘制模式");
            app_state.set_mode(GameMode::Drawing);
            search_resource.search = None;
            search_resource.auto_search = false;
        }
    }
}

pub fn handle_save_map(
    mut reader: MessageReader<crate::game::events::SaveMapEvent>,
    map_resource: Res<GameMapResource>,
    city_manager_resource: Res<CityManagerResource>,
) {
    for _ in reader.read() {
        let mut cells = Vec::new();
        for (coord, cell) in map_resource.map.cells() {
            cells.push((*coord, cell.cell_type, cell.city_id));
        }

        let mut cities = Vec::new();
        for city in city_manager_resource.manager.cities().values() {
            cities.push(CitySaveData {
                id: city.id,
                owner: city.owner,
                center: city.center,
                area: city.area.iter().cloned().collect(),
                max_expansion_radius: city.max_expansion_radius,
            });
        }

        let save_data = SaveData {
            map_radius: map_resource.map.radius(),
            min_city_distance: city_manager_resource.manager.min_distance,
            max_expansion_radius: city_manager_resource
                .manager
                .cities()
                .values()
                .next()
                .map_or(5, |c| c.max_expansion_radius),
            cells,
            cities,
        };

        if let Ok(json) = serde_json::to_string(&save_data) {
            if let Err(e) = fs::write("map_save.json", json) {
                error!("保存地图失败: {}", e);
            } else {
                info!("保存地图成功: 城池数={}", save_data.cities.len());
            }
        }
    }
}

pub fn handle_load_map(
    mut reader: MessageReader<crate::game::events::LoadMapEvent>,
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
    mut app_state: ResMut<AppState>,
    mut map_resource: ResMut<GameMapResource>,
    mut city_manager_resource: ResMut<CityManagerResource>,
    hex_query: Query<Entity, With<HexEntity>>,
    shared_materials: Res<SharedMaterials>,
) {
    for _ in reader.read() {
        if let Ok(json) = fs::read_to_string("map_save.json") {
            if let Ok(save_data) = serde_json::from_str::<SaveData>(&json) {
                info!(
                    "加载地图: 半径={}, 城池数={}",
                    save_data.map_radius,
                    save_data.cities.len()
                );
                app_state.set_map_radius(save_data.map_radius);
                app_state.set_min_city_distance(save_data.min_city_distance);
                app_state.set_max_expansion_radius(save_data.max_expansion_radius);

                let mut map = GameMap::new(save_data.map_radius);
                for (coord, cell_type, city_id) in &save_data.cells {
                    map.set_cell_type(coord, *cell_type);
                    map.set_city_id(coord, *city_id);
                }

                let mut city_manager = CityManager::new(save_data.min_city_distance);
                for city_data in &save_data.cities {
                    let mut city = City::new(
                        city_data.id,
                        city_data.owner,
                        city_data.center,
                        city_data.max_expansion_radius,
                    );
                    city.area = city_data.area.iter().cloned().collect();
                    city_manager.cities_mut().insert(city.id, city);
                }

                map_resource.map = map;
                map_resource.grid = HexGrid::new(save_data.map_radius, app_state.hex_size());
                city_manager_resource.manager = city_manager;

                for entity in hex_query.iter() {
                    commands.entity(entity).despawn();
                }

                render_map(
                    &mut commands,
                    &mut meshes,
                    &mut materials,
                    &shared_materials,
                    &map_resource.map,
                    &map_resource.grid,
                    app_state.hex_size(),
                );
            } else {
                error!("加载地图失败: JSON解析错误");
            }
        } else {
            error!("加载地图失败: 无法读取文件 map_save.json");
        }
    }
}
