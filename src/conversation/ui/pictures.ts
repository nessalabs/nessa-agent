const NOISE = `precision highp float;
uniform float t,a,b; uniform vec2 r; uniform float z;
float h1(vec2 p){p=fract(p*vec2(.1031,.1030));p+=dot(p,p.yx+33.33);return fract((p.x+p.y)*p.x);}
float ns(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*f*(f*(f*6.-15.)+10.);return mix(mix(h1(i),h1(i+vec2(1,0)),f.x),mix(h1(i+vec2(0,1)),h1(i+vec2(1,1)),f.x),f.y);}
float fb(vec2 p){float s=0.,m=.5;for(int i=0;i<5;i++){s+=m*ns(p);p=mat2(1.6,1.2,-1.2,1.6)*p+7.3;m*=.5;}return s;}`

export const RAIN = `${NOISE}
vec3 sky(vec2 p){
 vec2 u=p/r; vec3 dry=mix(vec3(.055,.15,.34),vec3(.25,.47,.70),pow(u.y,1.15));
 vec3 wet=mix(vec3(.105,.145,.20),vec3(.30,.385,.47),u.y);
 vec3 c=mix(dry,wet,a);
 vec2 q=p/150.; q.x+=t*.05; float w=fb(q*vec2(1.,1.9)+fb(q*1.3+t*.03)*.9);
 float k=smoothstep(mix(.52,.34,a),mix(.86,.80,a),w);
 c=mix(c,mix(vec3(.42,.60,.82),vec3(.44,.52,.60),a),k*mix(.42,.55,a));
 return c;}
void main(){
 vec2 p=vec2((gl_FragCoord/z).x,r.y-(gl_FragCoord/z).y); vec2 off=vec2(0.); float li=0.,sh=0.;
 for(int L=0;L<2;L++){ float fl=float(L); float g=mix(30.,17.,fl); vec2 q=p/g+fl*9.7; vec2 id=floor(q); float n=h1(id+fl*31.);
  float life=fract(t*.09*(.5+n)+n*13.); float on=step(n,b*.36)*step((id.y+1.-fl*9.7)*g,r.y-34.)*smoothstep(0.,.12,life)*(1.-smoothstep(.75,1.,life));
  vec2 c=id+.5+(vec2(h1(id+3.1),h1(id+8.7))-.5)*.5; float s=(.12+.17*h1(id+5.5))*on; vec2 v=(q-c)*vec2(1.12,.95);
  float l=length(v); if(s>.02&&l<s){vec2 m=v/s; float e=smoothstep(s,s*.72,l); off-=m*g*1.6*e; li+=e*smoothstep(.55,.0,length(m-vec2(-.35,-.42)))*.55; sh+=e*smoothstep(.45,1.,m.y*.6+l/s*.5)*.10;} }
 float cw=46.; float ci=floor(p.x/cw); float cn=h1(vec2(ci,4.));
 float cy=fract(t*(.07+.10*cn)+cn*7.)*(r.y+190.)-20.; float on=step(cn,b*.85);
 float cx=(ci+.5+(cn-.5)*.4)*cw+sin(p.y*.05+cn*20.)*2.; float dx=p.x-cx, dy=p.y-cy;
 float tr=on*smoothstep(2.6,.6,abs(dx))*smoothstep(-110.,-4.,dy)*step(dy,0.); off.x-=dx*3.*tr; li+=tr*.07;
 float hd=length(vec2(dx,dy*(dy<0.?.6:1.))); if(on>0.&&hd<5.){float e=smoothstep(5.,3.4,hd); off-=vec2(dx,dy)*7.*e; li+=e*smoothstep(2.4,.3,length(vec2(dx+1.6,dy+1.8)))*.6;}
 vec3 c=sky(p+off)+li-sh; c+=(h1((gl_FragCoord/z).xy)-.5)/200.; gl_FragColor=vec4(c,1.);}`

export const CLOUDS = `${NOISE}
void main(){
 vec2 p=vec2((gl_FragCoord/z).x,r.y-(gl_FragCoord/z).y); vec2 u=p/r;
 vec3 c=mix(vec3(.03,.31,.60),vec3(.17,.52,.81),u.y);
 float x=t*9.+a*900.;
 for(int i=0;i<3;i++){ float k=float(i); vec2 q=vec2(p.x+x*(1.+k*.8),p.y)/mix(95.,62.,k*.5); q.y*=2.1; q+=k*17.;
  float w=fb(q+vec2(0.,fb(q*1.6+t*.02)*.7)); float band=smoothstep(.12+k*.17,.75+k*.17,u.y);
  float m=smoothstep(.50,.80,w)*band; float lit=smoothstep(.0,.16,w-fb(q+vec2(-.10,.22)));
  c=mix(c,mix(vec3(.36,.62,.86),vec3(.74,.88,1.),lit),m*.40); }
 c+=(h1((gl_FragCoord/z).xy)-.5)/200.; gl_FragColor=vec4(c,1.);}`
