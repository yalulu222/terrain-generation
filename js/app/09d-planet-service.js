  // ---------- PlanetService: 화면 코드가 planet 데이터를 조회하는 창구 ----------
  // 지금은 동기 호출. Worker 로 옮길 때는 서비스 구현만 바꾸는 것이 목표
  class PlanetService{
    constructor(wasmBridge){this.wasm=wasmBridge}
    getTileInfo(tileId){return this.wasm.getTileInfo(tileId)}
    getLayer(view){return this.wasm.getLayer(view)}
  }
  // 기존 WASM 조회를 모아 TileInfo(HTML 이 아닌 일반 값)로 돌려준다
  var planetBridge={
    // 색 전용 갱신용. 화면 상태(viewTemp 등, showPent)는 아직 전역에서 읽고, view 는 캐시 키로만 씀
    getLayer:function(view){return {view:view,colors:computeLayer(view)}},
    getTileInfo:function(i){var T=LAST.T,p=LAST.v[i],land=T.kind[i]>1&&!T.lk[i];
      var c=T.clm&&T.clm[i];
      return {tileId:i,
        glacier:glacSea(T,i,p),
        river:T.kind[i]>1||T.lk[i]?readRiver(T,i):null,
        lake:T.lk[i]?lakeSim(T,i):null,
        temperature:{value:tempOf(T,i,p),warmest:c&&c.Tw>-90?c.Tw:null,coldest:c&&c.Tw>-90?c.Tc:null},
        humidity:{value:humField(T)[i],recycled:T.rc?T.rc[i]:0},
        rain:rainField(T)[i],
        biome:land&&T.bio?readBiome(T,i,p):null}}
  };
  var planetService=new PlanetService(planetBridge);
