// A dedicated worker keeps model decoding and inference off the UI thread.
importScripts('../TinyASR/recognizer.js');
let recognizer;
self.onmessage=async({data:{language,audio,rate}})=>{
  try{
    recognizer??=await openTinyASR(language,async file=>{
      const response=await fetch('../TinyASR/'+file,{mode:'same-origin'});
      if(!response.ok)throw Error('asset');
      return response.arrayBuffer();
    });
    const scale=rate/16000;
    const pcm=new Float32Array(Math.min(960000,Math.floor(audio.length/scale)));
    for(let i=0;i<pcm.length;i++){
      const a=Math.floor(i*scale),b=Math.min(audio.length,Math.max(a+1,Math.floor((i+1)*scale)));
      let sum=0;
      for(let k=a;k<b;k++)sum+=audio[k];
      pcm[i]=sum/(b-a);
    }
    self.postMessage({text:recognizer(pcm)});
  }catch{self.postMessage({error:true})}
};
