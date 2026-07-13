use bevy::prelude::*;
use bevy::sprite_render::ColorMaterial;

use crate::render::colors::{
    COLOR_EMPTY, COLOR_ENEMY_CITY_AREA, COLOR_ENEMY_CITY_CENTER, COLOR_EXPANDED, COLOR_FRONTIER,
    COLOR_MOUNTAIN, COLOR_PATH, COLOR_PLAYER_CITY_AREA, COLOR_PLAYER_CITY_CENTER, COLOR_VISITED,
};

#[derive(Resource, Clone)]
pub struct SharedMaterials {
    pub empty: Handle<ColorMaterial>,
    pub mountain: Handle<ColorMaterial>,
    pub player_city_center: Handle<ColorMaterial>,
    pub player_city_area: Handle<ColorMaterial>,
    pub enemy_city_center: Handle<ColorMaterial>,
    pub enemy_city_area: Handle<ColorMaterial>,
    pub visited: Handle<ColorMaterial>,
    pub frontier: Handle<ColorMaterial>,
    pub expanded: Handle<ColorMaterial>,
    pub path: Handle<ColorMaterial>,
}

impl SharedMaterials {
    pub fn init(materials: &mut ResMut<Assets<ColorMaterial>>) -> Self {
        Self {
            empty: materials.add(ColorMaterial::from(COLOR_EMPTY)),
            mountain: materials.add(ColorMaterial::from(COLOR_MOUNTAIN)),
            player_city_center: materials.add(ColorMaterial::from(COLOR_PLAYER_CITY_CENTER)),
            player_city_area: materials.add(ColorMaterial::from(COLOR_PLAYER_CITY_AREA)),
            enemy_city_center: materials.add(ColorMaterial::from(COLOR_ENEMY_CITY_CENTER)),
            enemy_city_area: materials.add(ColorMaterial::from(COLOR_ENEMY_CITY_AREA)),
            visited: materials.add(ColorMaterial::from(COLOR_VISITED)),
            frontier: materials.add(ColorMaterial::from(COLOR_FRONTIER)),
            expanded: materials.add(ColorMaterial::from(COLOR_EXPANDED)),
            path: materials.add(ColorMaterial::from(COLOR_PATH)),
        }
    }
}