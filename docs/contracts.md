# 데이터 계약

계약 객체에는 함수, getter, WASM 뷰를 넣지 않는다. typed array 는 버퍼 전체를 소유한다. 검사: `node tools/check-contracts.js`

| 계약 | 만드는 곳 | 필드 |
|---|---|---|
| WorldConfig | `makeWorldConfig()` | level, seed, erode, jit, G, CRUST_CELLS, CRUST_CORES, CRUST_MODE, CRUST_SHAPE, oldClimate, fingerprint, DV, CHG, C |
| ViewState | `makeViewState()` | view, env, showPent, relief, river, flow |
| WorldSnapshot | `planetService.getWorldSnapshot(worldId)` | world{id,sea,depthK}, pent, plates, sinfo, linfo, riverT, rivers, 타일 배열 |
| MeshBuffers | `buildMeshData(cfg,W,vs).buffers` | positions, normals, indices, colors, weights, centers, gridIndex, borderIndex, crustIndex, river, riverLines, arrows, carve, pents, ringStart |
| LayerData | `planetService.getLayer(worldId,vs)` | view, colors |
| TileInfo | `planetService.getTileInfo(worldId,tileId)` | tileId, glacier, river, lake, temperature, humidity, rain, biome |

- `C` 의 상수 인덱스 순서는 바꾸지 않는다.
- `buildMeshData(...).retained`(CS, RT, tp)는 계약이 아니라 타일 선택·재색칠용 내부 값이다.
- 내부 월드 데이터 `T` 는 계약이 아니다 (WASM 뷰와 getter 포함).
