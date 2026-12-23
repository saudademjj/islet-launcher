// A seeded pixel-art clearing between the lakeshore and the earth cutaway.
// The base layer is painted only on resize, biome change or nightfall.
const Forest=(()=>{
  function random(seed){return ()=>((seed=Math.imul(seed,1664525)+1013904223>>>0)/4294967296)}
  function paint(canvas,biome,night){
    const narrow=canvas.clientWidth<720;
    const pixel=narrow?2:Math.min(3.5,Math.max(2.25,canvas.clientWidth/505));
    const w=canvas.width=Math.ceil(canvas.clientWidth/pixel),h=canvas.height=Math.ceil(canvas.clientHeight/pixel);
    if(!w||!h)return;
    const g=canvas.getContext('2d'),r=random(586161);
    const n=m=>Math.floor(r()*m);
    const fill=(x,y,a,b,c)=>{g.fillStyle=c;g.fillRect(Math.floor(x),Math.floor(y),Math.ceil(a),Math.ceil(b))};
    const grad=(y0,y1,...cs)=>{
      const m=g.createLinearGradient(0,y0,0,y1);
      cs.forEach((c,i)=>m.addColorStop(i/(cs.length-1),c));return m;
    };
    const glow=(x,y,a,c)=>{
      const m=g.createRadialGradient(x,y,0,x,y,a);
      m.addColorStop(0,c);m.addColorStop(1,c.slice(0,7)+'00');
      fill(x-a,y-a,2*a,2*a,m);
    };
    const edge=Landscape.edge(biome,night);
    const cold=biome==='taiga', pink=biome==='cherry', cap=biome==='mushroom';
    const [sky,haze,far,middle,near,dark,shade,bark,light,moss,bright,bud]=night?
      ['#16394c','#376780','#29556d','#1b4259','#103045','#0a2032','#061523','#112534','#163646','#1d4957','#387071','#94d6c2']:
      cold?['#497989','#90b7ba','#568396','#345c71','#204258','#123144','#0e2233','#183344','#31515d','#396670','#6b9691','#c2dee1']:
      pink?['#7a737f','#e9a88d','#996f79','#6e5267','#443c58','#2b2e40','#151e30','#322941','#58384c','#774456','#a75b68','#f8a194']:
      cap?['#7a6991','#d3a1af','#886894','#5d4d77','#41395d','#232844','#161c32','#262038','#493453','#634474','#9b6995','#ffd28b']:
      ['#286759','#9bb878','#4c886b','#286457','#174943','#0c342f','#071f24','#14312d','#325043','#346943','#619053','#b2c976'];
    // Cool staggered peaks and trunks, with light mist caught between them.
    fill(0,0,w,h,grad(0,h,sky,haze,sky,middle,dark,dark));
    const pine=(x,y,height,c,c2)=>{
      const trunk=Math.max(1,Math.floor(height*.021));
      fill(x-trunk,y,trunk*2-1,height,c);
      const pitch=Math.max(4,Math.round(height*.075));
      for(let j=3;j<height*.9;j++){
        const fringe=.5+.5*(j%pitch)/pitch;
        const spread=Math.floor((j*.19+1)*fringe);
        const cut=Math.max(1,Math.floor(spread*.16));
        fill(x-spread-n(cut),y+j,spread+2,1,c2);
        fill(x,y+j,spread+1+n(cut),1,c);
        if(j%pitch===pitch-1){
          fill(x-spread,y+j,2,2,c2);fill(x+spread,y+j,2,2,c);
        }
      }
    };
    for(let row=0;row<4;row++){
      const c=[far,middle,near,dark][row];
      for(let x=-10;x<w+18;x+=n(8)+7+row*4){
        const y=h*(.04+row*.158+r()*.11+.037*Math.sin(x*.11));
        const height=Math.ceil(h*(.24+row*.026+r()*.24));
        pine(x,y,height,c,c);
        fill(x-1,y+height-5,2,h,c);
      }
      const y=h*(.25+.14*row);
      fill(0,y,w,h-y,grad(y,y+h*.23,c+'00',c));
    }
    // Clumps are built in discrete steps so the foliage stays crisp at any scale.
    function clump(x,y,a,b,base,lit){
      const k=a>10?2:1;
      for(let i=-a;i<a;i+=k){
        const d=Math.sqrt(Math.max(0,1-(i/a)**2));
        const top=Math.floor(y-b*d+n(3)-1);
        const floor=Math.floor(y+b*d+n(4)-2);
        fill(x+i,top,k,Math.max(1,floor-top+1),base);
        if(lit&&r()<.78)fill(x+i,top,k,Math.max(1,Math.floor(d*b*.46)-n(3)),lit);
      }
    }
    for(let j=0;j<w/5;j++){
      clump(n(w),h*(.63+.24*r()),4+n(12),4+n(8),dark,near);
    }
    // Slanted, broken shafts of light at the open edges of the canopy.
    for(const side of [0,1]){
      for(let j=0;j<7;j++){
        const start=side?w-r()*w*.25:r()*w*.25;
        const len=1+n(13), ang=(side?1:-1)*(.23+.055*r());
        const tint=night?'#a4e1ff':pink?'#ffe4c5':'#fff8a2';
        const ray=grad(0,h*.69,tint+'00',tint+(j%2?'0d':'17'),tint+'00');
        for(let y=0;y<h*.69;y+=2)fill(start+y*ang,y,len+y*.024,2,ray);
      }
    }
    fill(0,0,w,h,grad(0,h,shade+'8c',shade+'42',shade+'64',shade+'00',shade+'b9'));
    // Forest floor rises on each side. Small shoots and caps catch the last light.
    const ground=x=>Math.floor(h*(.955-.19*Math.abs(x/w*2-1)**2)+2*Math.sin(x*.13)+2*Math.sin(x*.053));
    for(let x=0;x<w;x++){
      const y=ground(x);
      fill(x,y,1,h-y,shade);
      fill(x,y-1-n(4),1,6,dark);
    }
    function vine(x,y,d){
      let v=x;
      for(let j=0;j<d;j++){
        if(n(9)===0)v+=n(3)-1;
        fill(v,y+j,1,1,near);
        if(n(4)===0){
          const dir=n(2)?1:-1;
          fill(v+dir,y+j,2,2,n(3)?moss:bright);
          fill(v+dir*2,y+j+1,1,2,dark);
        }
      }
    }
    function trunk(right,offset,a,height){
      const s=right?-1:1;
      const x=right?w-offset:offset;
      const sway=r()*5;
      const xAt=y=>x+s*Math.floor(Math.sin(y/h*5+sway)*3+3-y/h*3);
      function limb(y,d,dir){
        const from=xAt(y);
        const thick=Math.floor(a*.42);
        for(let j=0;j<d;j++){
          const t=from+dir*j;
          const v=Math.floor(y-Math.sqrt(j)*3-j*.43+2*Math.sin(j*.16));
          const width=Math.floor(thick*(1-j/d))+2;
          fill(t,v,1,width+1,bark);
          fill(t,v+width-1,1,2,shade);
          if(n(4)>0)fill(t,v,1,2,light);
          if(n(7)===2)vine(t,v+width,4+n(23));
          if(n(5)===2)clump(t,v-3,3+n(5),2+n(3),dark,moss);
        }
      }
      limb(height*(.22+r()*.18),Math.floor(a*2.4),s);
      limb(height*.53,Math.floor(a*1.7),-s);
      for(let j=0;j<height;j++){
        const u=j/height;
        const width=Math.floor(a*(.72+.38*u+.9*Math.max(0,u-.86)*6));
        const mid=xAt(j),l=mid-Math.floor(width/2);
        fill(l,j,width,1,shade);
        fill(l+width*.18,j,width*.55,1,bark);
        fill(right?l:l+width-3,j,3,1,light);
        if(n(6)===1)fill(l+n(width),j,1+n(3),4+n(10),shade);
        if(n(4)===2)fill(mid+s*width*.32,j,1+n(2),2,light);
        if(u>.87)fill(mid-width*.28,j,width*.69,1,dark);
      }
      for(let j=0;j<12;j++){
        const y=n(height*.84),t=xAt(y)+s*a*.44;
        if(j%4===0)vine(t,y,9+n(32));
        else fill(t-2,y,3+n(4),1+n(2),n(2)?dark:moss);
      }
      for(let j=0;j<13;j++){
        const t=x+(r()-.45)*a*3;
        clump(t,ground(t)-n(13),3+n(8),3+n(4),dark,n(3)?near:moss);
      }
    }
    for(const right of [false,true]){
      const span=narrow?7:Math.floor(Math.min(w*.044,h*.127));
      trunk(right,narrow?1:span*(right?.69:.91),span,Math.floor(h*.82));
      if(!narrow)trunk(right,span*(right?2.34:2.02),Math.floor(span*.44),Math.floor(h*.83));
    }
    // Overhead leaves share their top edge with the strip of grass above.
    for(let j=0;j<4;j++){
      const c=[shade,dark,near,edge][j];
      const lit=[dark,near,moss,edge][j];
      for(let x=-10;x<=w+20;x+=4+n(8)){
        const depth=(.65+Math.pow(Math.abs(x/w*2-1),4)*2.35);
        const y=Math.floor(h*(.082-j*.026)*depth+Math.sin(x*.072)*2);
        const a=7+n(10),b=3+n(6);
        if(j<2&&n(4)===0)vine(x,y,7+n(21));
        fill(x-a*.5,0,a,Math.max(0,y),c);
        clump(x,y,a,b,c,lit);
        if(j===1&&r()<.46)clump(x,y+b,3+n(6),2+n(3),dark,near);
      }
    }
    for(let j=0;j<w*.98;j++){
      const x=n(w),y=n(h*.07);
      fill(x,y,n(3)+1,1,n(3)?dark:light);
    }
    fill(0,0,w,h*.046,grad(0,h*.046,edge,edge+'00'));
    fill(0,0,w,2,edge);
    function fern(x,y,len,s){
      for(let j=0;j<len;j++){
        const u=j/len,k=x+s*Math.floor(j*.8),v=y-Math.floor(j*(1.8-u));
        fill(k,v,1,2,moss);
        if(j%3===1){
          const d=1+Math.floor(Math.sin(u*Math.PI)*5);
          for(let q=1;q<d;q++){
            fill(k-s*q*.38,v-q,2,1,q>d*.7?bright:moss);
            fill(k+s*q,v+q*.46,1,2,near);
          }
        }
      }
    }
    function mushroom(x,y,a){
      const capColor=night?'#37b3b2':cap?'#e097c9':'#d76b3b';
      const spot=night?'#b5fff2':'#ffdc8f';
      const foot=night?'#7db6b8':'#daac70';
      fill(x-1,y-a,Math.max(2,a*.52),a,foot);
      for(let i=-a;i<=a;i++){
        const d=Math.floor(Math.sqrt(Math.max(0,a*a-i*i))*.78);
        fill(x+i,y-a-d,1,d+2,capColor);
        if(i%3===1||i===-2)fill(x+i,y-a-d+1,1,1,spot);
        fill(x+i,y-a+1,1,1,night?'#28707e':'#993b3a');
      }
      if(night)glow(x,y-a,a*2,'#67fffb38');
    }
    for(let side=0;side<2;side++){
      const s=side?-1:1, from=side?w-1:0;
      const spread=Math.min(w*.29,h*.59);
      for(let j=0;j<spread*.8;j++){
        const x=from+s*n(spread), y=ground(x)+n(h*.11)-3;
        clump(x,y,3+n(9),2+n(5),n(2)?shade:dark,n(4)?near:moss);
      }
      for(let j=0;j<spread*.37;j++){
        const x=from+s*n(spread),y=ground(x)+n(15);
        fern(x,y,5+n(16),n(2)?s:-s);
      }
      for(let j=0;j<spread*.33;j++){
        const x=from+s*n(spread),y=ground(x)-2+n(7);
        fill(x,y,1,3+n(6),moss);
        fill(x,y-2,1+n(2),2,n(2)?bud:bright);
        if(j%6===0)fill(x-1,y-3,3,2,night?'#b0d4d0':pink?'#ffd1bd':'#ffcf79');
      }
      const base=from+s*(side?.44:.25)*spread;
      for(let j=0;j<3;j++){
        const x=base+s*(j===1?10:j===2?-7:0);
        mushroom(x,ground(x)+2,j===0?6:j===1?4:3);
      }
    }
    // Leave the hotbar and its single line of text in the shade.
    const shadeWidth=w*(narrow?.94:.74);
    g.save();
    g.translate(w*.5,h*.88);g.scale(1,h*.47/shadeWidth);
    glow(0,0,shadeWidth*.59,shade+'f5');
    g.restore();
    for(let j=0;j<(narrow?28:70);j++){
      const x=n(w),y=n(h);
      if(x>w*.26&&x<w*.74)continue;
      if(j%5===0)glow(x,y,5+n(6),night?'#4efdb749':'#ffe87031');
      fill(x,y,1,1,night?'#95cfb8':bud);
    }
    // Broken contour of moss and grass above the roots in the soil below.
    fill(0,h*.918,w,h*.085,grad(h*.918,h-1,edge+'00',edge+'5c'));
    for(let x=0;x<w;x++){
      const u=Math.abs(2*x/w-1);
      const y=h-Math.floor(2+n(3)+u**3*h*.056+1.5*Math.sin(x*.14)+Math.cos(x*.079));
      fill(x,y,1,h-y,edge);
      if(n(4))fill(x,y-1-n(3),1,2+n(3),n(3)?moss:near);
      if(n(6)===0)fill(x,y-1-n(4),1,2,bright);
      if(u>.65&&n(4)===1)fill(x,y+n(6),1+n(2),1,near);
    }
    fill(0,h-1,w,1,edge);
  }
  function fireflies(container){
    const r=random(319767);
    for(let i=0;i<36;i++){
      const a=document.createElement('i');
      const x=2+Math.pow(r(),1.6)*19;
      a.style.cssText=`left:${i%2?x:100-x}%;top:${8+r()*82}%;--duration:${3.3+r()*5}s;--delay:${-r()*8}s;--dx:${Math.round(r()*54-27)}px;--dy:${Math.round(r()*40-20)}px`;
      container.append(a);
    }
  }
  // Locations are measured in the original 16:10 Worlds capture.
  function trail(container,biome){
    const [x,y,main,light]={
      plains:[.59,.29,'#a8cf42','#e0ec80'],
      cherry:[.33,.29,'#ff91ae','#ffd2da'],
      mushroom:[.85,.29,'#eeb3ff','#fff3af'],
      taiga:[.33,.655,'#c6eeff','#fff']
    }[biome];
    const w=container.clientWidth,h=container.clientHeight;
    const r=random(23);
    for(let j=0;j<6;j++){
      const el=document.createElement('i'),size=w<600?2:3;
      const a=w*(x+.105*r()-.052),b=h*(y+.045*r()-.02);
      const arc=w*(.028+r()*.049)*(j%2?1:-1);
      el.style.cssText=`left:${a}px;top:${b}px;width:${size}px;height:${size}px;background:${main};box-shadow:${size}px 0 ${light},0 ${size}px ${main}${biome==='taiga'?`,-${size}px 0 ${light},0 -${size}px ${light}`:''};opacity:0`;
      container.append(el);
      const travel=b+(20+24*r());
      const frame=(u,dx,opacity)=>({offset:u,opacity,transform:`translate(${Math.round(arc*dx)}px,${Math.round((u-1)*travel)}px)`});
      const anim=el.animate([frame(0,-.7,0),frame(.22,.45,.88),frame(.47,.8,1),frame(.7,-.36,1),frame(.88,-.29,.85),frame(1,0,0)],{duration:1150+480*r(),delay:75*j,easing:'ease-out'});
      anim.onfinish=()=>el.remove();
    }
  }
  return {paint,fireflies,trail};
})();
