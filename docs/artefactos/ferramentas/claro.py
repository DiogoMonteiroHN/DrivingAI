import re,sys
M={'#2A2724':'#F3EFE8','#1E1C1A':'#E9E3D8','#1F1D1A':'#E9E3D8','#322F2B':'#FBF8F2','#35322D':'#F7F3EC','#3A3631':'#ECE6DC',
'#47423B':'#DDD5C8','#5A544B':'#C9C0B2','#F4EFE6':'#24231F','#D9D1C4':'#3F3B35','#AFA698':'#6B645A','#7D766B':'#8F877B',
'#5CC98B':'#1A7A43','#F0C239':'#8A6300','#EE6A52':'#C23A22','#B77CF2':'#7A3FC0','#E0915A':'#9C5222','#3B3424':'#F3E6C4',
'#F6D466':'#8A6300','#FFFFFF':'#000000'}
src,dst=sys.argv[1],sys.argv[2]
s=open(src).read()
s=s.replace('#CD1E26; color: #FFFFFF','@@CTA1@@').replace('#CD1E26;color:#FFFFFF','@@CTA2@@')
s=re.sub(r'#[0-9A-Fa-f]{6}\b', lambda m: M.get(m.group(0).upper(), m.group(0)), s)
s=s.replace('@@CTA1@@','#CD1E26; color: #FFFFFF').replace('@@CTA2@@','#CD1E26;color:#FFFFFF')
s=s.replace('/_blob/227c4d659ecd2121d2773ad1393c9441','/_blob/a49da8f7d2befac6aef9bb149dcab667')
s=re.sub(r'rgba\(\s*0\s*,\s*0\s*,\s*0\s*,', 'rgba(36,35,31,', s)
open(dst,'w').write(s)
