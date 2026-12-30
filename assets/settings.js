/* 宏观工作台 · 共享设置（deck 与各 iframe 页同源共享 localStorage；改动经 postMessage 实时同步） */
(function(){
  var DEF = {zoom:1, fontScale:1, theme:"dark", colorMode:"cn", compact:false};
  var css = document.createElement("style");
  css.textContent = [
    "[data-theme=light]{--bg:#f4f6f9;--bg2:#eceff4;--panel:#ffffff;--panel2:#ffffff;--panel3:#f0f3f7;",
      "--line:#e3e4e8;--line2:#d6d7da;--tx:#1d1d1f;--tx2:#424245;--tx3:#86868b;",
      "--gold:#0071e3;--gold2:#0a84ff;--up:#d70015;--dn:#1d9a4e;--cyan:#0369a1;--violet:#7c3aed;",
      "--acc:#0369a1;--acc2:#0a84ff}",
    /* 浅色下修正硬编码浅色文字（深色主题专用色） */
    "[data-theme=light] .mainline,[data-theme=light] .mainline p{color:#3d4450}",
    "[data-theme=light] .mainline b,[data-theme=light] .mainline .hlr{color:#b03030}",
    "[data-theme=light] .mainline .hlg{color:#0c7a4f}",
    "[data-theme=light] .ai{background:rgba(124,58,237,.05);border-color:rgba(124,58,237,.3)}",
    "[data-theme=light] .ai b,[data-theme=light] .ai .t{color:#6d28d9}",
    "[data-theme=light] .plan b{color:#8f6d1e}",
    "[data-theme=light] .chip,[data-theme=light] .badge{color:#3d4450}",
    "[data-theme=light] .chip.bad{color:#c02222;border-color:rgba(217,43,43,.45)}",
    "[data-theme=light] .chip.ok{color:#0c7a4f;border-color:rgba(15,157,88,.45)}",
    "[data-theme=light] .chip.warn{color:#0a84ff;border-color:rgba(10,132,255,.4)}",
    "[data-theme=light] .chip.vr.bad{background:#fdecec}",
    "[data-theme=light] .chip.vr.ok{background:#e8f6ee}",
    "[data-theme=light] .btn.ghost{color:#3d4450}",
    /* 高亮态反色：浅色下高亮按钮统一深底白字（.sbtn.on 走 --acc 覆盖；白字直写的选中态这里兜住） */
    "[data-theme=light] .sbtn.on{color:#fff}",
    "[data-theme=light] .rbtn.on{color:#fff}",
    "[data-theme=light] .tab.on{color:#fff}",
    "[data-theme=light] .pick .rk,[data-theme=light] .px,[data-theme=light] .pct{color:inherit}",
    "[data-theme=light] .px.up{color:#c02222}[data-theme=light] .px.dn{color:#0c7a4f}",
    "[data-theme=light] .stat,[data-theme=light] .pcard,[data-theme=light] .idx,[data-theme=light] .pick{box-shadow:0 1px 2px rgba(22,25,31,.06)}",
    "[data-theme=light] .tabbar{background:linear-gradient(180deg,#ffffff,#eef1f4);border-bottom:1px solid var(--line)}",
    /* 行业轮动页（rotation.html）基础浅色适配：其 CSS 已变量化，仅需覆盖根变量 + 少量硬编码 */
    "[data-theme=light] .mainline{border-color:#c9d7ea}",
    "[data-theme=light] .badge.warn{color:#0a84ff;background:rgba(10,132,255,.06);border-color:rgba(10,132,255,.4)}",
    "[data-theme=light] .chip.warn{color:#0a84ff;border-color:rgba(10,132,255,.4)}",
    "[data-theme=light] .caveat{color:#0369a1;background:rgba(10,132,255,.05);border-color:rgba(10,132,255,.4)}",
    "[data-theme=light] .badge.warn{color:#0a84ff;background:rgba(10,132,255,.06);border-color:rgba(10,132,255,.4)}",
    "[data-theme=light] .chip.engine{color:#0a84ff;border-color:rgba(10,132,255,.4);background:rgba(10,132,255,.06)}",
    "[data-theme=light] .nbbig{background:linear-gradient(160deg,rgba(3,105,161,.06),rgba(3,105,161,.02));border-color:#b6d4e8}",
    "[data-theme=light] .badge{color:#3d4450}",
    "[data-theme=light] .caveat{color:#0369a1;background:rgba(10,132,255,.05);border-color:rgba(10,132,255,.4)}",
    "[data-theme=light] .hint{color:#7b828c}",
    "[data-theme=light] body{background-image:radial-gradient(1100px 520px at 12% -8%, rgba(10,132,255,.06), transparent 62%),",
      "radial-gradient(900px 460px at 92% 4%, rgba(56,189,248,.05), transparent 60%)!important}",
    "[data-theme=light] .mainline{background:rgba(10,132,255,.07)}",
    "body.compact section{margin-bottom:10px} body.compact .panel{padding:10px 12px}",
    "body.compact .pcard{padding:10px 12px} body.compact .cards{gap:8px} body.compact header{padding-bottom:8px;margin-bottom:10px}"
  ].join("");
  document.head.appendChild(css);

  function load(){
    try{ return Object.assign({}, DEF, JSON.parse(localStorage.getItem("wb_settings")||"{}")); }
    catch(e){ return Object.assign({}, DEF); }
  }
  function save(s){ localStorage.setItem("wb_settings", JSON.stringify(s)); try{ apply(); }catch(e){} }
  function apply(){
    var s = load();
    if(document.body){
      document.body.style.zoom = s.zoom;
      document.body.style.fontSize = Math.round(14*s.fontScale)+"px";
      document.body.classList.toggle("compact", !!s.compact);
    }
    document.documentElement.dataset.theme = s.theme;
    var r = document.documentElement.style;
    if(s.colorMode === "us"){
      r.setProperty("--up", "#12b981"); r.setProperty("--dn", "#f5455c");
      r.setProperty("--upSoft", "#0d6b4d"); r.setProperty("--dnSoft", "#8e2231");
    } else {
      r.removeProperty("--up"); r.removeProperty("--dn");
      r.removeProperty("--upSoft"); r.removeProperty("--dnSoft");
    }
  }
  window.addEventListener("message", function(e){
    if(e.data && e.data.type === "wb_settings") apply();
    if(e.data && e.data.type === "wb_refresh_data" && typeof window.WBReloadData === "function"){
      try{ window.WBReloadData(); }catch(err){ console.warn("WBReloadData", err); }
    }
  });
  window.addEventListener("storage", function(e){ if(e.key === "wb_settings") apply(); });
  document.addEventListener("DOMContentLoaded", apply);
  apply();
  window.WBSettings = {load:load, save:save, apply:apply, DEF:DEF};
})();
