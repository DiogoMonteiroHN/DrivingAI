import json,os,sys,time,urllib.request,urllib.error
K=os.environ['MUAPI_API_KEY']; B='https://api.muapi.ai/api/v1/'
def call(path,body=None):
    r=urllib.request.Request(B+path,data=json.dumps(body).encode() if body else None,
        headers={'x-api-key':K,'Content-Type':'application/json'},method='POST' if body else 'GET')
    try: return json.load(urllib.request.urlopen(r,timeout=60))
    except urllib.error.HTTPError as e:
        d=json.load(e); return d.get('detail',d) if isinstance(d.get('detail'),dict) else d
nome,voz,estilo,pace,texto=sys.argv[1:6]
cen={'eng':"Engenheiro de corrida calmo, direto, voz grave e segura, poucas palavras, pela rádio da equipa.",
     'pil':"Piloto concentrado ao volante, com esforço e adrenalina, frase curta, pela rádio da equipa.",
     'fec':"Voz do engenheiro, calma e confiante, a fechar o anúncio, sem efeito de rádio."}[nome[:3]]
body={"speakers":[{"speaker_id":"Speaker 1","voice_name":voz,"style":estilo,"pace":pace,"accent":"Neutral",
       "audio_profile":"Português europeu (Portugal), pronúncia de Lisboa."}],
      "dialogue_turns":[{"speaker_id":"Speaker 1","text":texto}],
      "scene":"Sim racing. Português de Portugal (sotaque europeu de Lisboa, nunca brasileiro). "+cen,"temperature":0.7}
r=call('gemini-2-5-pro-tts',body); rid=r.get('request_id') or r.get('id'); print(nome,'pedido',rid,r if not rid else '',flush=True)
st=None
for _ in range(60):
    time.sleep(3); s=call(f'predictions/{rid}/result'); st=s.get('status')
    if st in('completed','succeeded','failed','error'): break
print(nome,st,json.dumps({k:v for k,v in s.items() if k in('error','outputs')})[:300])
out=(s.get('outputs') or [None])[0]
if out: urllib.request.urlretrieve(out,nome+os.path.splitext(out.split('?')[0])[1]); print('guardado',nome)
