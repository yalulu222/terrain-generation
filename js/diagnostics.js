/* exact-result computation reuse only; no terrain formula or generation parameter changes. */
/* Early diagnostic hook: runs before the application's main script. */
(function () {
  'use strict';
  var records = [];
  var panel = null;
  var pending = false;
  function str(v) {
    try { return String(v); } catch (_) { return '[문자열 변환 실패]'; }
  }
  function describe(v) {
    if (v == null) return v === null ? 'null' : 'undefined';
    if (v instanceof Error) return {
      name: v.name || 'Error', message: v.message || '',
      stack: v.stack || '', cause: v.cause ? describe(v.cause) : undefined
    };
    if (typeof ErrorEvent !== 'undefined' && v instanceof ErrorEvent) return {
      eventType: v.type, message: v.message, filename: v.filename,
      line: v.lineno, column: v.colno, error: describe(v.error), phase: window.__hpPhase || '(idle)',
      bubbles: v.bubbles, cancelable: v.cancelable,
      eventPhase: v.eventPhase, defaultPrevented: v.defaultPrevented,
      stackNow: (new Error('capture stack')).stack
    };
    if (v && typeof v === 'object' && v.type && v.target) {
      var t = v.target, tag = t.tagName ? String(t.tagName).toLowerCase() : '';
      var detail = { eventType: v.type, targetTag: tag || '(window/document)',
        isTrusted: !!v.isTrusted, bubbles: !!v.bubbles, cancelable: !!v.cancelable };
      if (t) {
        if (t.src) detail.src = t.src;
        if (t.href) detail.href = t.href;
        if (t.crossOrigin != null) detail.crossOrigin = t.crossOrigin;
        if (t.type) detail.resourceType = t.type;
      }
      if (typeof v.message === 'string') detail.message = v.message;
      if (v.error) detail.error = describe(v.error);
      return detail;
    }
    if (typeof v === 'object') {
      var o = {};
      try {
        Object.getOwnPropertyNames(v).slice(0, 40).forEach(function (k) {
          try { var x = v[k]; o[k] = x instanceof Error ? describe(x) : (typeof x === 'function' ? '[function]' : x); }
          catch (_) { o[k] = '[읽기 실패]'; }
        });
        if (!Object.keys(o).length) return str(v);
        return o;
      } catch (_) { return str(v); }
    }
    return str(v);
  }
  function env() {
    var result = {
      userAgent: navigator.userAgent,
      url: location.href,
      protocol: location.protocol,
      online: navigator.onLine,
      secureContext: !!window.isSecureContext,
      viewport: window.innerWidth + 'x' + window.innerHeight,
      pixelRatio: window.devicePixelRatio || 1,
      applicationPhase: window.__hpPhase || '(idle)',
      readyState: document.readyState,
      origin: window.origin || '(unknown)',
      frame: (function(){try{var f=window.frameElement;return f?{tag:f.tagName,sandbox:f.getAttribute('sandbox'),src:f.getAttribute('src'),allow:f.getAttribute('allow')}:null}catch(e){return 'frame access denied'}})(),
      scripts: Array.prototype.map.call(document.scripts,function(s){return {src:s.src||'(inline)',type:s.type||'classic',crossOrigin:s.crossOrigin||'',async:!!s.async,defer:!!s.defer}}),
      threeLoadAttempts: window.__hpThreeLoadAttempts || [],
      recentScriptResources: (function(){try{return performance.getEntriesByType('resource').filter(function(x){return /\.js(?:[?#]|$)|three/i.test(x.name)}).slice(-12).map(function(x){return {name:x.name,duration:Math.round(x.duration),transferSize:x.transferSize||0}})}catch(e){return []}})()
    };
    // Do not allocate a diagnostic WebGL context: mobile browsers have a limited context budget.
    // The real renderer reports its capabilities after initialization; diagnostics stay side-effect free.
    result.webglProbe = '진단 코드에서 별도 WebGL 컨텍스트를 만들지 않음';
    result.webgl2 = window.__hpWebGL2 == null ? 'not-probed' : !!window.__hpWebGL2;
    result.webgl = window.__hpWebGL == null ? 'not-probed' : !!window.__hpWebGL;
    return result;
  }
  function render() {
    if (!document.body) { pending = true; return; }
    if (!panel) {
      panel = document.createElement('section');
      panel.id = 'hpRuntimeDiagnostics';
      panel.style.cssText = 'position:fixed;left:7px;right:7px;top:7px;max-height:72vh;overflow:auto;z-index:2147483647;padding:11px;border:2px solid #ff6b6b;border-radius:10px;background:#170d12;color:#fff;font:12px/1.45 ui-monospace,SFMono-Regular,Menlo,monospace;white-space:pre-wrap;overflow-wrap:anywhere;box-shadow:0 3px 18px #0009;';
      var bar = document.createElement('div');
      bar.style.cssText = 'display:flex;gap:8px;position:sticky;top:0;background:#170d12;padding-bottom:8px;';
      var title = document.createElement('b');
      title.textContent = '실행 오류 상세 기록 · 확장 진단';
      title.style.cssText = 'flex:1;font:600 14px -apple-system,BlinkMacSystemFont,sans-serif;';
      var copy = document.createElement('button');
      copy.textContent = '내용 복사';
      copy.style.cssText = 'padding:5px 9px;border:1px solid #9aa;border-radius:6px;background:#29333b;color:white;';
      copy.onclick = function () {
        var text = panel.querySelector('pre').textContent;
        if (navigator.clipboard && navigator.clipboard.writeText) {
          navigator.clipboard.writeText(text).then(function () { copy.textContent = '복사됨'; }, function () { fallbackCopy(text); });
        } else fallbackCopy(text);
      };
      var close = document.createElement('button');
      close.textContent = '닫기';
      close.style.cssText = copy.style.cssText;
      close.onclick = function () { panel.style.display = 'none'; };
      bar.appendChild(title); bar.appendChild(copy); bar.appendChild(close);
      var pre = document.createElement('pre');
      pre.style.cssText = 'margin:0;font:inherit;white-space:pre-wrap;overflow-wrap:anywhere;';
      panel.appendChild(bar); panel.appendChild(pre);
      document.body.appendChild(panel);
    }
    panel.style.display = 'block';
    var text = '환경 정보\n' + JSON.stringify(env(), null, 2) + '\n\n오류 기록 (최신순)\n';
    records.slice(-12).reverse().forEach(function (r, i) {
      text += '\n[' + (i + 1) + '] ' + r.time + ' / ' + r.where + '\n' + r.details + '\n';
    });
    panel.querySelector('pre').textContent = text;
  }
  function fallbackCopy(text) {
    try {
      var ta = document.createElement('textarea'); ta.value = text;
      ta.style.cssText = 'position:fixed;left:-9999px;top:0;';
      document.body.appendChild(ta); ta.focus(); ta.select();
      var ok = document.execCommand('copy'); ta.remove();
      var b = panel && panel.querySelector('button'); if (b) b.textContent = ok ? '복사됨' : '복사 실패';
    } catch (_) {}
  }
  function report(where, data) {
    var normalized = describe(data);
    var detail;
    try { detail = typeof normalized === 'string' ? normalized : JSON.stringify(normalized, null, 2); }
    catch (_) { detail = str(normalized); }
    records.push({ time: new Date().toLocaleTimeString(), where: where, details: detail });
    if (records.length > 30) records.shift();
    render();
  }
  window.__hpDiag = { report: report, note: function (where, data) { records.push({time:new Date().toLocaleTimeString(),where:where,details:JSON.stringify(describe(data),null,2)}); if(records.length>30)records.shift(); } };
  // Rust 실패를 화면에 표시
  var warn0=console.warn;console.warn=function(){warn0.apply(console,arguments);try{report('console.warn',Array.prototype.map.call(arguments,function(x){return x instanceof Error?x.name+': '+x.message:String(x)}).join(' '))}catch(_){}};
  var rs='';Object.defineProperty(window,'__hpRustStatus',{configurable:true,get:function(){return rs},set:function(v){rs=v;if(/실패/.test(v))report('Rust 실패',String(v))}});
  // Global script errors are recorded once by window.onerror below; keeping both handlers duplicates every event.
  window.addEventListener('unhandledrejection', function (e) { report('unhandledrejection', { reason: e.reason, promise: e.promise }); });
  
  // Capture errors that ordinary window.onerror cannot attribute in sandboxed srcdoc viewers.
  document.addEventListener('error', function(e){
    var t=e.target||{}, tag=(t.tagName||'').toLowerCase();
    if(tag==='script'||tag==='link'||tag==='img') report('resource load error', {tag:tag,src:t.src||'',href:t.href||'',crossOrigin:t.crossOrigin||'',type:t.type||''});
  }, true);
  window.addEventListener('securitypolicyviolation', function(e){report('securitypolicyviolation',{directive:e.violatedDirective,blockedURI:e.blockedURI,sourceFile:e.sourceFile,line:e.lineNumber,column:e.columnNumber,disposition:e.disposition});});
  window.onerror=function(message,source,line,column,error){report('window.onerror property',{message:message,source:source,line:line,column:column,error:describe(error),phase:window.__hpPhase||'(idle)',stack:(new Error('window.onerror stack')).stack});return false;};
  // Wrap async callbacks so errors thrown inside RAF/timers retain a real Error.stack.
  var nativeRAF=window.requestAnimationFrame&&window.requestAnimationFrame.bind(window);
  if(nativeRAF) window.requestAnimationFrame=function(fn){return nativeRAF(function(ts){try{fn(ts)}catch(e){report('requestAnimationFrame callback',e);throw e;}})};
  var nativeTimeout=window.setTimeout.bind(window);
  window.setTimeout=function(fn,delay){var args=Array.prototype.slice.call(arguments,2);if(typeof fn!=='function')return nativeTimeout.apply(window,arguments);return nativeTimeout(function(){try{fn.apply(window,args)}catch(e){report('setTimeout callback',e);throw e;}},delay);};
  document.addEventListener('DOMContentLoaded', function () { if (pending) render(); });
})();
