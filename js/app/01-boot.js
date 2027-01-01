(function(){
  // WASM 인스턴스는 하나만: 위에서 만든 __hpX를 그대로 씀
  var x=window.__hpX||null;
  window.__hpRust=x;
  window.__hpRustStatus=x?'Rust/WASM 활성':'WASM 로드 실패';
  window.__hpRustReady=Promise.resolve(x);
})();


(function(){
  function showDiagnostic(where,err){
    if(window.__hpDiag) window.__hpDiag.report(where, err);
    else {
      var box=document.getElementById('runtimeDiagnostic');
      if(!box){box=document.createElement('pre');box.id='runtimeDiagnostic';box.style.cssText='position:fixed;left:8px;right:8px;top:8px;max-height:65vh;overflow:auto;z-index:99999;padding:12px;border:1px solid #d66;border-radius:10px;background:#250e12;color:#ffe8e8;font:12px/1.5 monospace;white-space:pre-wrap;overflow-wrap:anywhere';document.body.appendChild(box)}
      box.textContent='실행 오류 이벤트: '+where+'\n'+String(err);
    }
  }
  addEventListener('unhandledrejection',function(e){showDiagnostic('unhandledrejection / app listener',e.reason)});
  function initApp(){
    var old=document.getElementById('threeLoadStatus');if(old)old.remove();

  var stage=document.getElementById('stage'),info=document.getElementById('info');
  var CBL=null,BRL=null,level=96,seed=Math.floor(Math.random()*100000),erode=true,jit=true,LAST=null,hl=null,AM=null,GL=null,BL=null,RM=null,CT=null,CK='';
  // 화면 상태는 UI 한 곳에 둔다. view 는 'terr','plate',... 하나, env 는 바이옴 화면의 환경 지표(없으면 null)
  var UI={view:'terr',env:null,relief:true,showPent:false,showRiv:true,showFlow:false,showGrid:true,showBord:true,showNames:false,showInfo:true};

