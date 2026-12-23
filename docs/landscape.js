// Scenery drawn at the same scale as the voxel island. All randomness is seeded.
const Landscape = (() => {
  const palettes = {
    plains:['#72bef3','#baebff','#fff6d1','#fffded','#e6f5ff','#c5e6f3','#83c5cf','#62a9b3','#417f8a','#77c9d9','#3f94b0','#327360','#3d925c','#67b955','#afe054','#ffce38'],
    cherry:['#f7a3a6','#ffd0b9','#fff3cb','#fff4d5','#ffdfc7','#f4c4be','#d39498','#af8086','#956576','#ecaca0','#c57677','#55485e','#935668','#e88d92','#ffbbb0','#fff4d9'],
    taiga:['#85b6dc','#cae7f4','#fff5ef','#f7ffff','#dfebf8','#bcd6e7','#85aab8','#58869c','#41657e','#97cbe6','#598ba4','#294d65','#427986','#8dc5c9','#ecffff','#fff9e4'],
    mushroom:['#c3b5ed','#eccff1','#ffefd6','#fff2dc','#f7dfeb','#dac5e5','#bb9ac3','#937ea7','#745e8f','#b69bcb','#907bb1','#563a69','#774679','#aa6590','#d684aa','#fcdd8c'],
    night:['#0a1d37','#183857','#3f6984','#486184','#384e71','#2c4365','#315a72','#244460','#16334f','#255276','#0d2e50','#0b2133','#113b46','#1c555a','#377776','#ffda72'],
    sunset:['#ea917a','#ffbf80','#ffdf9c','#fff1c4','#ffcf94','#f59374','#d57561','#b86258','#864b53','#fc995b','#ae5452','#2c3541','#52404a','#885055','#b75d4c','#ffc962'],
  };
  const rand = seed => () => ((seed=Math.imul(1664525,seed)+1013904223>>>0)/4294967296);
  function brush(canvas,pixel,seed) {
    const w=canvas.width=Math.ceil(canvas.clientWidth/pixel), h=canvas.height=Math.ceil(canvas.clientHeight/pixel);
    let g=canvas.getContext('2d');
    const r=rand(seed);
    function layer(next){
      if(!next)return g;
      next.width=w;next.height=h;
      g=next.getContext('2d');
      return g;
    }
    const b=(x,y,width,height,c)=>{g.fillStyle=c;g.fillRect(Math.floor(x),Math.floor(y),Math.ceil(width),Math.ceil(height))};
    const grad=(y1,y2,...colors)=>{let m=g.createLinearGradient(0,y1,0,y2);colors.forEach((c,i)=>m.addColorStop(i/(colors.length-1),c));return m};
    return {w,h,b,g,r,grad,layer};
  }
  function scene(canvas,biome,night,mode='sky',planes=[]){
    const main=mode==='sky', port=mode==='port', harbor=mode==='harbor';
    const pixel=canvas.clientWidth<620?2.5:Math.max(2.6,Math.min(4,canvas.clientWidth/480));
    let {w,h,g,b,r,grad,layer}=brush(canvas,pixel,147);
    if(!w||!h)return;
    const mobile=main&&canvas.clientWidth<=850;
    const compact=main&&canvas.clientWidth<=1180;
    const horizonClear=main&&!mobile&&h*pixel<824;
    const [top,mid,low,white,lit,shade,far,middle,near,water1,water2,green,leaf,grass,lime,bud]=palettes[night?'night':port?'sunset':biome];
    const line=Math.round(h*(main?.834:harbor?.64:.76));
    b(0,0,w,h,grad(0,line,top,mid,low));
    if(night){
      for(let i=0;i<w*h/380;i++){
        const x=r()*w,y=r()*line;
        if (main && y<h*.115) continue;
        g.globalAlpha=(r()*.7+.25)*(main && (mobile?y<h*.49:x<w*.46)?.22:1);
        b(x,y,1,1,'#fffbc0'); if(i%16===0){b(x-1,y,3,1,'#fffbc0');b(x,y-1,1,3,'#fffbc0')}
      }
      if(biome==='taiga')for(let i=0;i<w;i++) {
        let y=h*(.31+Math.sin(i/35)*.054+Math.cos(i/21)*.06);
        const top=Math.max(0,y-h*(.15+r()*.05));
        b(i,top,1,y-top,grad(top,y,'#3ef8d800','#3ef8d81d','#4bffb159','#4bffb100'));
      }
      g.globalAlpha=1;
    }
    function sun(x,y,s){
      const m=g.createRadialGradient(x,y,0,x,y,3*s);
      m.addColorStop(0,night?'#f0faff54':'#fff6aebd');m.addColorStop(1,'#ffffda00');
      b(x-3*s,y-3*s,6*s,6*s,m);
      for(let i=-s;i<=s;i++){
        const l=Math.round(Math.sqrt(s*s-i*i));
        b(x-l,y+i,2*l+1,1,night?'#fffce3':i<0?'#fffdd6':'#ffefad')
      }
      if(night){b(x-3,y-2,3,3,'#d5dfdd');b(x+2,y+1,2,2,'#dbe5e2')}
    }
    const sunX=w*(port?.698:.64);
    if(port||harbor)sun(sunX,line-(port?16:24),port?Math.min(18,Math.round(w*.082)):11);
    else if(!mobile)sun(w*(compact?.932:.914),h*(compact?.195:.22),compact?10:12);
    function cloud(x,y,s,opacity=1){
      // A bank of overlapping, stepped cumulus lobes with warm tops and blue undersides.
      g.globalAlpha=opacity;
      const center=-14+r()*23,peak=12+r()*11;
      const lobes=[[-31,7,3+r()*3],[center,11+r()*5,peak],[26,12,3+r()*4]];
      for(let a=-21;a<26;a+=6+r()*5) lobes.push([a,7+r()*7,4+r()*10*(1-Math.abs(a)/40)+Math.max(0,7-Math.abs(a-center))]);
      let seed=r()*3;
      for(let i=-40;i<=40;i+=2){
        let height=0;
        for (let [a,k,t] of lobes)height=Math.max(height,t*Math.sqrt(Math.max(0,1-((i-a)/k)**2)));
        height=Math.round((height+Math.sin(seed+i/2)*1.2)/2)*2;
        if(height<1)continue;
        const edge=Math.floor(Math.sin(i*.32)*1.3+Math.cos(i*.15));
        const l=x+Math.floor(i*s),dx=Math.ceil(2*s);
        b(l,y-height*s,dx,(height+2+edge)*s,shade);
        b(l,y-height*s,dx,Math.max(1,(height-1+edge)*s),lit);
        const k=Math.max(1,Math.round((height*.46+Math.cos(i*.25+seed)*3)/2)*2);
        b(l,y-height*s,dx,Math.min(k,height)*s,white);
        if(k<height-2&&Math.sin(i*.12)>.5)b(l,y-(height-k)*s+2,dx,Math.max(1,s),white);
      }
      for(let i=0;i<9;i++)b(x+(r()*95-47)*s,y+(r()*8-3)*s,(r()*13+3)*s,Math.max(1,s),i%2?lit:white);
      g.globalAlpha=1;
    }
    if(main&&!mobile) {
      cloud(-w*.055,h*.206,1.15,.91);cloud(w*.312,h*.17,.73,.69);cloud(w*.591,h*.33,compact?.8:1.13,.89);
      cloud(w*.775,h*.178,.58,.67);cloud(w*1.026,h*.406,1.95,.96);cloud(w*.472,h*.613,.75,.66);
      cloud(-w*.06,h*.59,1.02,.9);
    } else {
      cloud(w*.015,h*(mobile?.56:.36),mobile?.68:.95,.9);cloud(w*(mobile?1.13:.92),h*.25,mobile?.56:.8,.72);
      cloud(w*(port&&w<260?.97:.86),h*(port?.46:.58),.5,.6);
    }
    // Vertical strokes make each conifer distinct even in distant silhouettes.
    function fir(x,y,n,a,z){
      n=Math.floor(n);b(x,y-n,1,n,a);
      for(let k=2;k<n-1;k++){
        const m=Math.floor((k*.18+1)*(.57+(k%4)*.18));
        b(x-m,y-n+k,m+1,1,z);b(x,y-n+k,m+1,1,a);
      }
    }
    function outcrop(x,y,s){
      x=Math.round(x); y=Math.round(y);
      const depth=s>12?1:.77;
      g.globalAlpha=depth;
      const drop=Math.round(s*.27);
      for(let i=-s;i<=s;i++){
        const v=i/s,f=Math.sqrt(1-Math.abs(v)),d=Math.ceil((.68+Math.sin(i*.62)*.1+.28*r())*s*f)+2;
        const top=y-Math.floor(f*2+r()*1.2);
        b(x+i,top,1,d,middle);
        b(x+i,top,1,Math.ceil(d*(i>=0?.8:.56)),far);
        if(r()>.7)b(x+i,top+d,1,r()*s*.29,middle);
        b(x+i,top,1,1,middle);
        if(i%s===0) b(x+i,top+2,1,r()*s*.4,far);
      }
      if(s>=9){
        fir(x-s*.68,y-1,s*.57,middle,far);fir(x+s*.28,y-2,s*.96,middle,far);
        fir(x+s*.58,y-2,s*.54,middle,far);
        b(x-5,y-6,6,4,middle);b(x-1,y-5,2,3,far);
        b(x-4,y-5,1,1,night?bud:lit);
        for(let i=0;i<3;i++)b(x-6+i,y-6-i,8-i*2,1,middle);
        b(x-drop,y,2,s*1.83,grad(y,y+s*1.83,white,lit+'00'));
        b(x-drop+2,y,1,s*1.6,grad(y,y+s*1.6,water1,lit+'00'));
        for(let j=0;j<6;j++)b(x-drop-3+r()*6,y+r()*s*1.6,1,1,lit);
      }else fir(x,y-1,s*1.2,middle,far);
      g.globalAlpha=1;
    }
    if(main&&!mobile){
      if(!compact){
        outcrop(w*.476,h*.495,11);
        outcrop(w*.443,h*.53,4);
      }
      outcrop(w*.955,h*.589,compact?11:15);
    }
    if(mobile&&w>192)outcrop(w*.91,h*.68,8);
    for(let i=0;i<w/36;i++){
      const x=r()*w;
      const left=main&&x<w*.45;
      cloud(x,line-r()*h*(left?.019:.098)-3,(.46+r()*.71)*(left?.63:1),.59);
    }
    for(let j=0;j<3;j++){
      const c=[far,middle,near][j];
      for(let x=0;x<w;x++){
        const u=x/w, slope=Math.pow(Math.abs(u-.53)*1.86,2);
        const noise=Math.sin(x*.038+j*4)+Math.sin(x*.086+1+j)+Math.cos(x*.141+j)*.44+Math.sin(x*.29)*.32;
        const ridge=(slope*(main?.13:.15)+.031+noise*.021-j*.034);
        const ceiling=main&&!mobile
          ? (horizonClear?.024:.042)+Math.max(0,.058-u)*1.28+Math.max(0,u-.36)*.86+.005*Math.sin(x*.089+j)
          : 1;
        const y=Math.floor(line-Math.max(0,Math.min(ceiling,ridge)*h)-r()*1.6);

        if(j===0)g.globalAlpha=.62;
        b(x,y,1,line-y,c);
        if(y<line-1&&x%2===0&&j>0)fir(x,y+2,(r()*5+j*1.35)*(horizonClear&&u<.43?.55:1),c,c);
        if(biome==='taiga'&&j===0&&y<line-h*.06)b(x,y,1,r()*4,lit);
        g.globalAlpha=1;
      }
    }
    b(0,line,w,h-line,grad(line,h,water1,water2));
    for(let i=0;i<w*(h-line)/14;i++){
      let x=r()*w,y=Math.round(line+r()*(h-line));
      g.globalAlpha=r()*.6+.16;
      b(x,y,r()*8+1,1,i%4?water1:lit);
      if(port||harbor){
        if(Math.abs(x-sunX)<(y-line)*.23+8)b(x,y,r()*6+2,1,night?'#9fcde9':'#ffeaa3')
      }
    }
    g.globalAlpha=1;
    if(main){
      const left=w*.39, horizon=line+Math.floor((h-line)*.31);
      for(let i=0;i<44;i++){
        const x=w*(.32+r()*.33), d=(.02+r()*.83)*(h-line);
        g.globalAlpha=.45+r()*.5;
        b(x,line+d,1+r()*7,1,night?'#a8d7ec':'#fff9c9');
      }
      g.globalAlpha=1;
      if(!mobile){
        b(left-6,horizon,12,1,green);b(left-5,horizon+1,9,1,near);
        b(left,horizon-10,1,10,middle);
        for(let i=1;i<9;i++){
          b(left+1,horizon-10+i,Math.ceil(i*.55),1,night?lit:'#fffce2');
          if(i>=4)b(left-1-(i-4)*.6,horizon-10+i,Math.ceil((i-3)*.6),1,night?shade:'#fff1bd');
        }
        b(left+1,horizon-10,3,1,night?bud:'#dd6447');
        b(left-2,horizon+4,6,1,lit);b(left-3,horizon+6,3,1,lit);
      }
    }
    if(main)g=layer(planes[0]);
    {
      for(let side=0;side<2;side++){
        for(let layer=0;layer<2;layer++){
          let len=w*((harbor?.12:.31)-layer*.085+side*.033);
          for(let i=0;i<len;i++){
            const x=side?w-1-i:i,u=(1-i/len);
            let y=Math.floor(line+(h-line)*(.44+.23*layer-u*.51)+2*Math.sin(i*.23));
            const n=Math.floor((.3+r()*.8)*u*(main?Math.min(35,h*.13):40))+4;
            if(main&&!mobile&&!side)y=Math.max(y,Math.floor(h*(horizonClear?.814:.79)+n*(1-Math.max(0,1-i/(w*.059)))));
            if(harbor||port)y+=Math.max(0,.48-u)*(h-line)*1.1;
            if(harbor&&side)y+=.12*(h-line);
            b(x,y,1,h-y,layer?green:near);
            if(i%3===0)fir(x,y+3,n,layer?green:near,layer?leaf:middle);
          }
        }
      }
    }
    if(port||harbor){
      // The lighthouse at the mouth of the bay.
      let x=w*(port?.18:.86),y=line+2;
      for(let i=0;i<30;i++) {
        let l=5-Math.floor(i/12);
        b(x-l,y-i,l*2,1,i%12<6?'#9d3834':'#efe2be');b(x+1,y-i,l-1,1,i%12<6?'#ea653b':'#fff6dc');
      }
      b(x-6,y-30,12,2,'#492e3e');b(x-3,y-36,6,6,'#492e3e');b(x-2,y-35,4,4,'#fff194');
      for(let i=0;i<5;i++)b(x-5+i,y-36-i,10-i*2,1,'#97322d');

      fir(x-11,y+2,21,green,leaf);fir(x+8,y+1,12,green,leaf);
    }
    if(port||harbor){
      const a=w*(port?.18:.86), y=line+2, r0=port?28:21;
      for(let j=-r0;j<=r0;j++){
        const x=a+j, height=8*(1-Math.abs(j)/r0)+r()*2;
        b(x,y+6-height,1,height+1,green);
        b(x,y+6-height,1,1+r()*2,leaf);
        if(r()<.5)b(x,y+6-height,1,1,grass);
        if(r()>.6)b(x,y+5,1,1,near);
        // The bank darkens the water. Leave gaps between small ripples.
        g.globalAlpha=.52;
        if(r()>.14)b(x,y+7,1,1+r()*2,near);
        g.globalAlpha=.33;
        if(r()>.54)b(x,y+9+r()*4,1+r()*3,1,r()>.6?water1:near);
        if(r()>.87)b(x,y+7+r()*3,1+r()*2,1,night?'#82b4ca':lit);
        g.globalAlpha=1;
      }
      const roofInk=night?'#321e37':'#803432';
      for(let k of [-1,1]){
        b(a+k*3,y-23,1,6,roofInk);
        b(a+k*4,y-11,1,6,roofInk);
      }
      b(a-1,y-26,2,3,roofInk);b(a-1,y-16,2,3,roofInk);
      b(a-1,y-5,3,5,roofInk);
      const shine=g.createRadialGradient(a,y-33,0,a,y-33,15);
      shine.addColorStop(0,'#fff4adce');shine.addColorStop(1,'#fddd5800');
      b(a-15,y-48,30,30,shine);
      // Pilings, mooring post, decking and reflections.
      const pier=a+(port?13:-28), deck=port?15:24;
      for(let j=1;j<deck;j+=6){
        b(pier+j,y+3,1,8,'#523336');b(pier+j,y+3,1,1,'#ffc17a');
        g.globalAlpha=.56;
        b(pier+j,y+11,1,2,near);b(pier+j-1,y+13,2,1,water1);
        g.globalAlpha=1;
      }
      b(pier,y+5,deck,2,'#65352f');b(pier,y+5,deck,1,night?'#986042':'#d08448');
      if(harbor){
        // The near dock has a lantern and a couple of small wooden chests.
        const lantern=pier+3;
        b(lantern,y-4,1,9,'#50333a');b(lantern-2,y-4,4,1,'#50333a');
        b(lantern-3,y-3,2,3,'#ef8833');b(lantern-3,y-3,1,2,'#ffed92');
        if(night){
          const glow=g.createRadialGradient(lantern-2,y-2,0,lantern-2,y-2,8);
          glow.addColorStop(0,'#ffce6380');glow.addColorStop(1,'#ffae2000');
          b(lantern-10,y-10,16,16,glow);
        }
        for(const j of [9,14]){
          const x=pier+j;
          b(x,y+1,5,4,'#61342c');b(x+1,y+2,3,2,'#c2723a');
          b(x+1,y+1,3,1,'#efa646');b(x+2,y+2,1,1,'#ffe090');
        }
      }
    }
    if(!main)return;
    g=layer(planes[1]);
    // Two banks of grass, seed heads, ferns and wildflowers frame the water.
    for(let side=0;side<2;side++){
      const length=w*(mobile?.43:.41);
      for(let i=0;i<length;i++){
        let u=1-i/length,x=side?w-i-1:i, y=Math.round(h-(h-line)*u*u*.84+Math.sin(i*.13)*2+Math.cos(i*.27)+r()*2);
        b(x,y,1,h-y+3,green);
        b(x,y-1,1,r()*6+4,leaf);b(x,y-2,1,2+r()*3,grass);
        if(r()>.45)b(x,y-r()*5-1,1,5,r()>.4?lime:grass);
        if(r()<.09&&u>.17){
          const a=3+Math.floor(r()*6);b(x,y-a,1,a,leaf);b(x-1,y-a+3,1,2,grass);
          b(x-1,y-a,3,2,r()>.5?bud:'#fff8db');b(x,y-a-1,1,3,'#fff5c1');b(x,y-a,1,1,'#ff943a');
        }
        if(u>.2&&r()<.35)b(x,y+r()*10+4,2,1,grass);
      }
    }
    for(let i=0;i<w;i++){
      const y=h-Math.floor(4+r()*3+Math.sin(i*.19)+2*Math.sin(i*.052));
      b(i,y,1,h-y,green);
      if(r()>.25)b(i,y-1,1,2,leaf);
      if(r()>.66)b(i,y-2,1,2,grass);
    }
  }
  function birds(canvas,night,biome,still) {
    const {w,h,b,g,r}=brush(canvas,innerWidth<620?2:3,173);
    const mobile=innerWidth<=850;
    const pts=Array.from({length:120},()=>[r()*w,r()*h,r()]);
    let timer, visible=true;
    function run(){
      clearTimeout(timer);
      const time=still?0:performance.now()/1000;
      g.clearRect(0,0,w,h);
      if(!night&&biome!=='taiga'){
        const ink=biome==='cherry'?'#965462':'#386584';
        for(let i=0;i<5;i++){
          let x=w*(mobile?.055:.484)+i*(mobile?6:8)+Math.sin(time*.21+i*.14)*6,y=h*(mobile?.544:.206)+[4,0,6,-4,2][i]+2*Math.sin(time*.6+i);
          const k=Math.round(Math.sin(time*3+i*7));
          b(x,y,1,1,ink);b(x-2,y+k,2,1,ink);b(x+1,y+k,2,1,ink);
        }
      }
      if(!mobile){
        // Short-lived sun and moon reflections on the stretch of water below the island.
        for(let i=0;i<27;i++){
          const [a,d,s]=pts[i],x=w*(.327+.311*a),y=h*(.841+.116*d);
          const f=Math.max(0,Math.sin(1.47*time+s*38));
          g.globalAlpha=f*f*(night?.62:.88);
          b(x,y,2+f*4,1,night?'#a9f1f6':'#fffccf');
          if(i%7===0&&f>.91)b(x+2,y-1,1,3,night?'#fffbd2':'#fffff4');
        }
      }
      for(let i=0;i<(biome==='plains'?18:biome==='taiga'?116:54);i++){
        const [a,d,s]=pts[i],x=(a+w+time*(1+s)*2+Math.sin(time*.74+i)*5)%w;
        const y=(d+(biome==='mushroom'||biome==='plains'?-1:1)*time*(5+s*4)%h+h)%h;
        if(y<h*.11)continue;
        g.globalAlpha=(.55+.37*Math.cos(i+time*1.4))*(innerWidth<851?y<h*.48?.3:1:x<w*.45?.28:1);
        b(x,y,biome==='cherry'&&i%2===0?2:1,1,biome==='cherry'?'#ff89a0':night?'#fff48a':'#ffffff')
      }
      g.globalAlpha=1;
      if(!still&&visible)timer=setTimeout(run,90);
    }
    const observer=new IntersectionObserver(([e])=>{visible=e.isIntersecting;if(visible)run();else clearTimeout(timer)});
    observer.observe(canvas);run();
    return ()=>{observer.disconnect();clearTimeout(timer)};
  }
  return {scene,birds,edge:(biome,night)=>palettes[night?'night':biome][11]};
})();
