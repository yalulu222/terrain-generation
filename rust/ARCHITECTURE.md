# planet 모듈 의존 관계
파일 맨 위의 use 줄이 다른 파일에서 가져다 쓰는 것 전부다.

## color_maps
- grid: mark
- crust_map: VO_OUT
- erosion_rivers: hp_coast_current, rb_n
- fire_biome: hyp3
- grid: IN, build, cross, fbm3, fd_cos, fd_sin, norm, vn
- rain_names: hp_plates_ptr
- river_graph_finish: CLIM, NB, RS_OUT, Rgb, STORE, STORE_SCRATCH, TILE, TS_OUT, hp_erosion_stage, hp_erosion_stage_ptr, hp_relief_stage, hp_relief_stage_ptr, hp_river_stage, hp_river_stage_ptr, hp_store_set, hp_tile_labels, hp_tile_stage, hp_tile_stage_ptr, hp_vent_marks, mix, nb_f64
- terrain_field: fw
- water_flow: C
## crust_map
- grid: Mulberry, fd_cos, fd_sin, hf, vn
- terrain_field: crust_stage1, fbm_split3, field, fw, gs, norm3, tec, v8_hypot3, wp
- water_flow: C, fd_exp
## erosion_rivers
- grid: cross, fbm3, fd_cos, fd_sin, rnd, vn
- terrain_field: sst, v8_hypot3
- water_flow: fd_exp
## fire_biome
- color_maps: Col, WORLD_STORE, hp_lake_temp
- grid: fbm3, fd_cos, fd_sin, vn
- rain_names: hp_biome
- river_graph_finish: CLIM, RG_OUT, RG_SLOPE
- water_flow: fd_exp
## grid
- 없음
## plates_driver
- water_flow: hp_c_ptr
- color_maps: hp_fw_from_plates, hp_gen_relief_inputs, hp_ico, hp_plate_grid, hp_plate_grid_apply, hp_world_run
- crust_map: hp_terrain_field_batch, hp_volcano_list
- fire_biome: hp_climate_cells, hp_climate_inputs
- grid: F, V
- rain_names: hp_plates, hp_plates_ptr
- river_graph_finish: CLIM, hp_climate_store
- terrain_field: hp_fw_nplate
## rain_names
- crust_map: hp_crust_map
- erosion_rivers: hp_moist_prep, hp_wind_rotate, hp_wind_smooth
- fire_biome: hp_climate_geometry, hp_ebm_solve, hyp3
- grid: BUF, Mulberry, fbm3, hp_climate_vapor, hp_face_noise, hp_wind_static_batch, ib, land_comps, merge_leaves, norm, pick, rnd, roughen, sea_basins, shape
- terrain_field: hp_tec_many
- water_flow: hp_flow_vector_project, hp_stress_kernel
## river_graph_finish
- water_flow: hp_c_ptr
- color_maps: Col
- crust_map: hp_terrain_field_batch, hp_terrain_volcano_batch
- erosion_rivers: hp_anabranch, hp_calm, hp_chains, hp_coast_current, hp_dampness, hp_delta, hp_drain_ends, hp_hydro_lakes, hp_interior_relief, hp_moist_prep, hp_old_belts, hp_pit_fill, hp_rift_islands, hp_river_basins, hp_river_cleanup, hp_river_tiles, hp_settle, hp_shape_land, hp_tile_finish, hp_wind_rotate
- fire_biome: hp_carve, hp_climate_cells, hp_climate_geometry, hp_ebm_solve, hp_fu_runoff, hp_space_rivers, hyp3
- grid: RNG, fbm3, hp_climate_firstpass, hp_wind_static_batch, vn
- rain_names: grid, hp_climate_final, hp_climate_init, hp_land_rank, hp_rain_field, hp_sample_map, hp_uplift, hp_vol_grid, hp_vol_grid_ptr, ocean_solve, wind_apply
- terrain_field: fw, hp_tec_many
- water_flow: hp_river_channel_select, hp_tree_kernel
## terrain_field
- grid: Mulberry, vn
- water_flow: C, fd_exp
## water_flow
- 없음
