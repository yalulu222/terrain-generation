# 데이터 계약

계약 객체에는 함수, getter, WASM 뷰를 넣지 않는다. typed array 는 버퍼 전체를 소유한다. 검사: `node tools/check-contracts.js`

| 계약 | 만드는 곳 | 필드 |
|---|---|---|
| WorldConfig | `makeWorldConfig()` | level, seed, erode, jit, G, CRUST_CELLS, CRUST_CORES, CRUST_MODE, CRUST_SHAPE, oldClimate, fingerprint, DV, CHG, C |
| ViewState | `makeViewState()` | view, env, showPent, showGrid, showBord, showNames, showInfo, relief, river, flow |
| WorldSnapshot | `planetService.getWorldSnapshot(worldId)` | world{id,sea,depthK,level,seed}, pent, plates, sinfo, linfo, riverT, rivers, screen{lineAlpha,txDiv,riverHead}, 타일 배열(kind lk ck vo vs dl bio ln ht pl cr tr sst sr sd q0) |
| MeshBuffers | `planetService.getMesh(worldId,vs).buffers` | positions, normals, indices, colors, weights, centers, gridIndex, borderIndex, crustIndex, river, riverLines, arrows, carve, pents, ringStart |
| LayerData | `getMesh(worldId,vs).layer`, `getLayer(worldId,vs)` | view, colors, info |
| TileInfo | `planetService.getTileInfo(worldId,tileId)` | tileId, landClass, glacier, river, lake, temperature, humidity, rain, biome{climate, reasons, season, fireCount, cover, south, soilCuts} |

- `C` 의 상수 인덱스 순서는 바꾸지 않는다.

## LayerData.info

`vs` 화면에 필요한 항목만 들어 있다. 나머지는 없다.

| 항목 | 화면 | 내용 |
|---|---|---|
| plates | plateType | {land, ocean} |
| ramp | temp, wet, rain | 범례 표본 색 `[r,g,b]` (위치는 `LEGEND_STOPS`) |
| biomes | bio (환경지표 없음) | {counts, total} |
| report | bio + env `res` | 물수지 보고 값 |
| density, binOffset | heat, stress, wind, cur, wet, rain, bio (환경지표 없음) | 항목별 분포 통계. 계산에 실패하면 `density` 없음 |
| land, sea | heat | 대륙별 지형 분포, 해수면 |

## 생성과 표시

- `generate(cfg,vs)`: PlanetService 로 월드·메시·LayerData·스냅샷을 만든다. 반환 `{snapshot, mesh, layer, fingerprint}`.
- `present(snapshot,mesh,layer,vs)`: 받은 값으로 장면·라벨·정보 패널을 만든다. PlanetService·planet WASM·`LAST`·`WC`·`CT`·`__C` 를 읽지 않는다 (`tools/check-view.js`).
- 지도·물감 지구본은 `present` 밖에서 `renderMap`·`getMapRivers`·`getWorldSnapshot` 으로 갱신한다.
- 화면 전환(`recolor`)은 `getLayer` 의 색과 `info` 를 쓴다.
- `buildMeshData(...).retained`(CS, RT, tp)는 계약이 아니라 타일 선택·재색칠용 내부 값이다.
- 내부 월드 데이터 `T` 는 계약이 아니다 (WASM 뷰와 getter 포함).
