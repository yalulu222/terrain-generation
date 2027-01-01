이어받는 작업이면 `HANDOFF.md` 를 먼저 읽는다.

# 작업 규칙

- 브라우저를 열지 않는다. 렌더링, 스크린샷 비교 금지.
- 확인은 빌드와 `node tools/gen-node.js .` 로 한다.
- "실행하지 마"라고 하면 아무것도 실행하지 않는다. 빌드까지만 한다.
- 고친 WASM 모듈만 빌드한다.
- 고정 대기(sleep, 고정 timeout 대기)를 넣지 않는다. 끝나면 바로 종료한다.
- 시키지 않은 확인 작업을 덧붙이지 않는다.
- 보고는 짧게, 결과부터.

## 빌드

```sh
node tools/build-wasm.js --verify      # planet 빌드, base64 반영, 해시 검증
node tools/build-wasm.js render        # 고친 모듈만 (render, tile_store, extra)
```

생성 결과를 일부러 바꾼 경우에만 `tools/baseline.txt` 를 갱신한다.
