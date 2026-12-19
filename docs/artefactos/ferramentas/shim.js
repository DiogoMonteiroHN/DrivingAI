(function(){
class DCLogic { constructor(p){ this.props = p || {}; this.state = {}; } setState(o){ Object.assign(this.state, o); } forceUpdate(){} }
window.DCLogic = DCLogic;
function resolve(path, scope){
  path = path.trim();
  if (path === 'true') return true; if (path === 'false') return false;
  if (/^-?\d+(\.\d+)?$/.test(path)) return Number(path);
  return path.split('.').reduce((o,k)=> o == null ? undefined : o[k], scope);
}
function interp(str, scope){
  const whole = str.match(/^\s*\{\{([^}]+)\}\}\s*$/);
  if (whole) { const v = resolve(whole[1], scope); return v == null ? '' : (typeof v === 'function' ? '' : String(v)); }
  return str.replace(/\{\{([^}]+)\}\}/g, (_, p) => { const v = resolve(p, scope); return v == null ? '' : String(v); });
}
function render(node, scope){
  for (const child of Array.from(node.childNodes)) {
    if (child.nodeType === 3) { if (child.nodeValue.includes('{{')) child.nodeValue = interp(child.nodeValue, scope); continue; }
    if (child.nodeType !== 1) continue;
    if (child.tagName === 'TEMPLATE' && child.hasAttribute('data-for')) {
      const list = resolve(child.getAttribute('data-for-list').replace(/[{}]/g,''), scope) || [];
      const as = child.getAttribute('data-for-as');
      const frag = document.createDocumentFragment();
      list.forEach((item, i) => { const c = child.content.cloneNode(true); const holder = document.createElement('div'); holder.appendChild(c); render(holder, Object.assign({}, scope, {[as]: item, $index: i})); while (holder.firstChild) frag.appendChild(holder.firstChild); });
      child.replaceWith(frag); continue;
    }
    if (child.tagName === 'TEMPLATE' && child.hasAttribute('data-if')) {
      const v = resolve(child.getAttribute('data-if-value').replace(/[{}]/g,''), scope);
      if (v) { const holder = document.createElement('div'); holder.appendChild(child.content.cloneNode(true)); render(holder, scope); const frag = document.createDocumentFragment(); while (holder.firstChild) frag.appendChild(holder.firstChild); child.replaceWith(frag); } else child.remove();
      continue;
    }
    for (const a of Array.from(child.attributes)) {
      if (/^on[A-Z]/.test(a.name) || a.name.startsWith('hint-')) { child.removeAttribute(a.name); continue; }
      if (a.value.includes('{{')) child.setAttribute(a.name, interp(a.value, scope));
    }
    if (child.tagName === 'TEMPLATE') continue;
    render(child, scope);
  }
}
document.addEventListener('DOMContentLoaded', () => {
  const x = document.querySelector('x-dc'); const sc = document.querySelector('script[type="text/x-dc"]');
  let props = {}; try { const dp = JSON.parse(sc.getAttribute('data-props') || '{}'); for (const k in dp) if (dp[k] && 'default' in dp[k]) props[k] = dp[k].default; } catch (e) {}
  const Comp = new Function('DCLogic', sc.textContent + '\n;return Component;')(DCLogic);
  const c = new Comp(props);
  if (typeof c.step === 'function') { for (let i = 0; i < 160; i++) c.step(); }
  const vals = c.renderVals();
  const helmet = x.querySelector('helmet'); if (helmet) { document.head.insertAdjacentHTML('beforeend', helmet.innerHTML); helmet.remove(); }
  render(x, vals);
  document.body.setAttribute('data-ready', '1');
});
})();
