import json, os
os.chdir('/tmp/claude-0/s/601613855533/scratchpad/canvas/project')
LC='/_blob/aa33be80c8643cee2e0bec5b0b261115'; LE='/_blob/4b6aafb49c891386973f0a56dd638ea1'
IC='/_blob/a49da8f7d2befac6aef9bb149dcab667'; IE='/_blob/227c4d659ecd2121d2773ad1393c9441'
AV='/_blob/04ab426dabbc92f4248e84b50cc47d9f'; IG='/_blob/aa00be58db3fa085b004e6a24583e440'; AD='/_blob/599aa6ad7f286869038e0f021cbd118a'
WM="font-family:'Barlow Semi Condensed',sans-serif;font-style:italic;font-weight:700"

def sw(hexc, name, use='', dark=False, border=False):
    b = 'border:1px solid #C9C0B2;' if border else ''
    return (f'<div style="flex:1 1 150px;min-width:0"><div style="height:84px;background:{hexc};{b}"></div>'
            f'<div style="padding:8px 0 0"><div style="font-weight:600;font-size:14px">{name}</div>'
            f'<div class="n" style="font-size:16px;color:#3F3B35">{hexc}</div><div style="font-size:12px;color:#6B645A">{use}</div></div></div>')

def row(items):
    return '<div style="display:flex;flex-wrap:wrap;gap:16px">' + ''.join(items) + '</div>'

def sec(num, title, body):
    return (f'<section style="padding:40px 56px;border-top:1px solid #DDD5C8"><div class="lbl">{num}</div>'
            f'<h2 class="n" style="margin:6px 0 20px;font-size:40px;font-weight:700;text-transform:uppercase">{title}</h2>{body}</section>')

def ui(mode):
    if mode == 'escuro':
        bg, sf, ln, tx, t2, t3 = '#2A2724', '#322F2B', '#47423B', '#F4EFE6', '#D9D1C4', '#AFA698'
        dat = [('#B77CF2', 'Roxo · melhor'), ('#5CC98B', 'Verde · teu melhor'), ('#F0C239', 'Amarelo · mais lento'), ('#EE6A52', 'Vermelho · perdes'), ('#E0915A', 'Cobre · DRS/referência')]
        ic = IE
    else:
        bg, sf, ln, tx, t2, t3 = '#F3EFE8', '#FBF8F2', '#DDD5C8', '#24231F', '#3F3B35', '#6B645A'
        dat = [('#7A3FC0', 'Roxo · melhor'), ('#1A7A43', 'Verde · teu melhor'), ('#8A6300', 'Amarelo · mais lento'), ('#C23A22', 'Vermelho · perdes'), ('#9C5222', 'Cobre · DRS/referência')]
        ic = IC
    lab = f'font:600 11px Inter,sans-serif;letter-spacing:.12em;text-transform:uppercase;color:{t3}'
    chips = ''.join(f'<div style="display:flex;align-items:center;gap:8px;font-size:13px;color:{t2}"><span style="width:14px;height:14px;background:{c}"></span>{n} <span class="n" style="color:{t3}">{c}</span></div>' for c, n in dat)
    def cell(l, v, c, last=False):
        br = '' if last else f'border-right:1px solid {ln};'
        return f'<div style="padding:16px 20px;{br}"><div style="{lab}">{l}</div><div class="n" style="font-size:40px;font-weight:600;color:{c}">{v}</div></div>'
    return (f'<div style="flex:1 1 560px;background:{bg};color:{tx};border:1px solid {ln}">'
            f'<div style="display:flex;align-items:center;gap:10px;padding:14px 20px;border-bottom:1px solid {ln}"><img src="{ic}" alt="" style="height:24px"><span style="{WM};font-size:21px">LapsMate</span><span style="margin-left:auto;{lab}">Modo {mode}</span></div>'
            f'<div style="display:flex;border-bottom:1px solid {ln}">' + cell('Melhor volta', '1:44.301', dat[1][0]) + cell('Volta ideal', '1:43.877', dat[0][0]) + cell('Delta', '+0.312', dat[3][0], True) + '</div>'
            f'<div style="padding:16px 20px;background:{sf};border-bottom:1px solid {ln};font-size:15px;color:{t2}">“Curva 1: estás a travar na placa dos 150. Trava nos 100.”</div>'
            f'<div style="padding:16px 20px;display:flex;flex-wrap:wrap;gap:10px 20px">{chips}</div>'
            f'<div style="padding:0 20px 20px"><span style="display:inline-block;padding:12px 20px;background:#CD1E26;color:#FFFFFF;font-weight:700">Experimentar grátis</span></div></div>')

doms = [('lapsmate.com', 'livre', 'Registar já', 'Site principal'),
        ('lapsmate.app', 'livre', 'Registar já', 'App e convites: lapsmate.app/r/CÓDIGO'),
        ('lapsmate.pt', 'por confirmar', 'Registar', 'Portugal → /pt'),
        ('lapsmate.com.br', 'livre', 'Registar', 'Brasil → /br'),
        ('lapsmate.es', 'por confirmar', 'Registar', 'Espanha → /es'),
        ('lapsmate.eu', 'por confirmar', 'Opcional', 'Proteção UE'),
        ('lapsmate.net · .io · .racing', 'livre', 'Opcional', 'Proteção'),
        ('lapmate.com · lapmate.app', 'registados por outros', '—', 'Risco de confusão (sem "s")')]
td = 'padding:10px 12px 10px 0;border-bottom:1px solid #DDD5C8'
dt = '<table style="width:100%;border-collapse:collapse;font-size:15px"><thead><tr>' + ''.join(
    f'<th class="lbl" style="text-align:left;padding:10px 12px 10px 0;border-bottom:1px solid #C9C0B2">{h}</th>' for h in ['Domínio', 'Estado a 19/12/2026', 'Recomendação', 'Para quê']) + '</tr></thead><tbody>'
for d, e, r, u in doms:
    col = {'livre': '#1A7A43', 'por confirmar': '#8A6300'}.get(e, '#C23A22')
    rc = '#CD1E26' if 'já' in r else '#24231F'
    dt += (f'<tr><td class="n" style="{td};font-size:19px;font-weight:600">{d}</td><td style="{td};color:{col};font-weight:600">{e}</td>'
           f'<td style="{td};color:{rc};font-weight:600">{r}</td><td style="{td};color:#3F3B35">{u}</td></tr>')
dt += ('</tbody></table><p style="font-size:13px;color:#6B645A;margin:12px 0 0">Verificado nos registos oficiais (RDAP). A disponibilidade muda: confirmar no momento da compra. '
       'Nada registado ainda. Mínimo para começar: .com + .app + .pt + .com.br. Reservar também @lapsmate nas redes (por confirmar).</p>')

box = 'display:flex;align-items:center;justify-content:center;height:220px'
logos = row([
    f'<div style="flex:1 1 300px;background:#F3EFE8;border:1px solid #DDD5C8;{box}"><img src="{LC}" alt="" style="height:150px"></div>',
    f'<div style="flex:1 1 300px;background:#2A2724;{box}"><img src="{LE}" alt="" style="height:150px"></div>',
    f'<div style="flex:1 1 300px;background:#FBF8F2;border:1px solid #DDD5C8;{box};gap:12px"><img src="{IC}" alt="" style="height:40px"><span style="{WM};font-size:34px">LapsMate</span></div>',
    f'<div style="flex:0 0 222px;background:#ECE6DC;{box}"><img src="{AV}" alt="" style="height:170px;border-radius:50%"></div>'])
logos += ('<div style="display:flex;flex-wrap:wrap;gap:24px;margin-top:20px;font-size:14px;color:#3F3B35;line-height:1.6">'
          '<div style="flex:1 1 300px"><b>Usar:</b> claro em papel, escuro em grafite; monograma + nome nos cabeçalhos; área livre = altura do “L”; mínimo 96 px (completo) e 32 px (monograma).</div>'
          '<div style="flex:1 1 300px"><b>Não:</b> mudar cores, esticar, rodar, sombras, sobre fotos com detalhe, corretor noutra cor, junto a logótipos de jogos ou da F1.</div>'
          '<div style="flex:1 1 300px"><b>Por fazer:</b> redesenho em vetor (SVG) e versão de favicon com traço grosso, por um designer.</div></div>')

uiblock = (row([ui('escuro'), ui('claro')]) + '<div style="margin-top:20px">' +
           row([sw('#2A2724', 'Fundo escuro', 'App, ao vivo'), sw('#322F2B', 'Superfície'), sw('#47423B', 'Linha'), sw('#F4EFE6', 'Texto (escuro)', '13,0:1', border=True), sw('#AFA698', 'Etiquetas (escuro)', '6,2:1')]) +
           '</div><div style="margin-top:16px">' +
           row([sw('#F3EFE8', 'Fundo claro', 'Site, painel', border=True), sw('#FBF8F2', 'Superfície', border=True), sw('#DDD5C8', 'Linha'), sw('#24231F', 'Texto (claro)', '13,7:1'), sw('#6B645A', 'Etiquetas (claro)', '5,1:1')]) +
           '</div><p style="font-size:14px;color:#3F3B35;margin:16px 0 0">Vermelho corretor é marca e ação; o vermelho de dados é outro tom e nunca vai para botões. Todas as cores de texto e dados com contraste ≥ 4,5:1.</p>')

azul = '<div style="display:grid;grid-template-columns:repeat(auto-fit,minmax(280px,1fr));gap:16px">' + ''.join(
    f'<div style="padding:18px;background:#FBF8F2;border:1px solid #DDD5C8"><div class="n" style="font-size:22px;font-weight:700">{t}</div><div style="font-size:14px;color:#3F3B35;margin-top:6px;line-height:1.5">{d}</div></div>'
    for t, d in [('Nenhum azul', 'Onde outros usam azul (DRS, links, comparações) usamos cobre, grafite ou roxo.'),
                 ('Papel, não branco', 'Fundo claro #F3EFE8. Branco puro só no corretor e no texto dos botões.'),
                 ('Escuro quente', 'Grafite #2A2724, nunca preto azulado. Ao vivo e app do PC em escuro por defeito.'),
                 ('Modo noite', 'Opção que o piloto liga: texto menos brilhante, cores menos saturadas.'),
                 ('Nada a piscar', 'Sem fundos animados. No ecrã ao vivo só se mexe o que é dado.'),
                 ('O utilizador escolhe', 'Claro ou escuro é sempre escolha do utilizador, guardada na conta. Nunca muda sozinho.')]) + '</div>'

tipo = ('<div style="display:flex;flex-wrap:wrap;gap:32px;align-items:flex-end">'
        '<div><div class="lbl">Números e títulos · Barlow Condensed</div><div class="n" style="font-size:88px;font-weight:700;line-height:1">1:43.877</div></div>'
        f'<div><div class="lbl">Marketing · Barlow Semi Condensed itálico</div><div style="{WM};font-size:52px;line-height:1.1">Trava nos 100.</div></div>'
        '<div style="flex:1 1 320px"><div class="lbl">Texto · Inter</div><div style="font-size:17px;line-height:1.55;color:#3F3B35">Perdes 0,28 s na curva 1. Estás a travar na placa dos 150: trava nos 100 e entra em 3.ª.</div></div></div>')

voz = '<div style="display:flex;flex-wrap:wrap;gap:16px;font-size:15px;line-height:1.55">' + ''.join(
    f'<div style="flex:1 1 300px;padding:16px;border-left:4px solid {c};background:#FBF8F2"><div style="font-weight:700">{t}</div><div style="color:#3F3B35;margin-top:4px">{d}</div></div>'
    for c, t, d in [('#1A7A43', 'Assim', '“Curva 4: trava nos 100. Entra em 3.ª, 118 km/h no meio.”'),
                    ('#C23A22', 'Assim não', '“Trava mais tarde!!! Estás a perder imenso tempo.”'),
                    ('#24231F', 'Regras', 'Tu, frases curtas, números e metros. PT-PT base; PT-BR, ES e EN com o mesmo tom. Sem números inventados no marketing.')]) + '</div>'

apps = row([f'<img src="{IG}" alt="Post Instagram" style="height:360px;border:1px solid #DDD5C8">',
            f'<img src="{AD}" alt="Anúncio 1200x628" style="height:360px;border:1px solid #DDD5C8">']) + \
       '<p style="font-size:13px;color:#6B645A;margin:12px 0 0">Textos provisórios. Faixa de corretor no máximo uma vez por peça.</p>'

html = f'''<!doctype html>
<html lang="pt-PT"><head><meta charset="utf-8"><title>LapsMate — brand book</title><script src="./support.js"></script></head><body><x-dc>
<helmet><link href="https://fonts.googleapis.com/css2?family=Barlow+Condensed:wght@500;600;700&amp;family=Barlow+Semi+Condensed:ital,wght@1,700&amp;family=Inter:wght@400;500;600;700&amp;display=swap" rel="stylesheet">
<style>body{{margin:0;background:#F3EFE8}}.n{{font-family:'Barlow Condensed',sans-serif;font-variant-numeric:tabular-nums}}.lbl{{font:600 11px Inter,sans-serif;letter-spacing:.12em;text-transform:uppercase;color:#6B645A}}</style></helmet>
<div style="background:#F3EFE8;color:#24231F;font-family:Inter,sans-serif">
<header style="display:flex;flex-wrap:wrap;align-items:flex-end;gap:32px;padding:56px 56px 40px">
<img src="{LC}" alt="Logótipo LapsMate" style="height:150px">
<div style="flex:1 1 400px"><div class="lbl">Brand book · v1 · 19/12/2026</div>
<h1 style="margin:8px 0 0;{WM};font-size:64px;line-height:1">O teu engenheiro de corrida. Por voz.</h1>
<p style="margin:12px 0 0;font-size:17px;color:#3F3B35;max-width:720px">Marca, app no PC, ecrã ao vivo, painel web e site. Tudo com pouca luz azul: grafite quente, papel em vez de branco, nenhum azul.</p></div></header>
<div style="height:14px;background:repeating-linear-gradient(-60deg,#CD1E26 0 26px,#FFFFFF 26px 52px)"></div>
{sec('01 · Logótipo', 'Monograma LM, a pista vista de cima', logos)}
{sec('02 · Cores da marca', 'Grafite, vermelho corretor e papel', row([sw('#24231F', 'Grafite', 'Logótipo e texto'), sw('#CD1E26', 'Vermelho corretor', 'Botão principal e corretor'), sw('#FFFFFF', 'Branco corretor', 'Só corretor e texto dos botões', border=True), sw('#F3EFE8', 'Papel', 'Fundo claro', border=True)]))}
{sec('03 · Interface', 'Modo escuro e modo claro', uiblock)}
{sec('04 · Pouca luz azul', 'Regra de marca: cansar pouco a vista', azul)}
{sec('05 · Tipografia', 'Barlow Condensed, Barlow Semi Condensed e Inter', tipo)}
{sec('06 · Voz', 'Como fala a marca', voz)}
{sec('07 · Domínios', 'Para registar o nome', dt)}
{sec('08 · Aplicações', 'Redes e anúncios', apps)}
</div></x-dc>
<script type="text/x-dc" data-dc-script data-props='{{"$preview":{{"width":1440,"height":3900}}}}'>
class Component extends DCLogic {{
  renderVals() {{ return {{}}; }}
}}
</script>
</body></html>'''
open('Marca.dc.html', 'w').write(html)

c = json.load(open('canvas.json'))
c['title'] = 'LapsMate — maquetes da app e da web'
B = c['boards']
B['Marca.dc.html'] = {'x': 0, 'y': -5200, 'w': 1440, 'h': 3900, 'title': 'Brand book — LapsMate (logótipo, cores claro/escuro, pouca luz azul, domínios)', 'expand': 'fill'}
B['LiveClaro.dc.html'] = {'x': 1520, 'y': -5200, 'w': 1440, 'h': 940, 'title': 'Ao vivo — modo claro', 'expand': 'fill', 'is_interactive': True}
B['DashboardClaro.dc.html'] = {'x': 3040, 'y': -5200, 'w': 1440, 'h': 1720, 'title': 'Web — análise da sessão, modo claro', 'expand': 'fill', 'is_interactive': True}
B['LandingClaro.dc.html'] = {'x': 5120, 'y': 2140, 'w': 1440, 'h': 4600, 'title': 'Site — página de vendas, modo claro (por defeito)', 'expand': 'fill'}
B['LandingMobileClaro.dc.html'] = {'x': 6640, 'y': 2140, 'w': 390, 'h': 3700, 'title': 'Site — telemóvel, modo claro, com a concorrência'}
B['Landing.dc.html']['title'] = 'Site — página de vendas (desktop), modo escuro'
B['LandingMobile.dc.html']['title'] = 'Site — telemóvel (tráfego pago), modo escuro, com a concorrência'
c['notes']['t0'] = {'x': 0, 'y': -5460, 'text': 'Marca LapsMate e modo claro', 'kind': 'title1', 'maxW': 4480}
c['notes']['s1']['text'] = 'v4 LapsMate: logótipo LM, botão principal vermelho corretor, modo claro (papel) e escuro (grafite quente), sem azul. Cores de tempos: roxo melhor absoluto, verde melhor pessoal, amarelo mais lento. Dados de exemplo; pista genérica.'
new = ['Marca.dc.html', 'LiveClaro.dc.html', 'DashboardClaro.dc.html']
c['order'] = new + [o for o in c['order'] if o not in new + ['LandingClaro.dc.html', 'LandingMobileClaro.dc.html']] + ['LandingClaro.dc.html', 'LandingMobileClaro.dc.html']
json.dump(c, open('canvas.json', 'w'), ensure_ascii=False)
print('ok')
