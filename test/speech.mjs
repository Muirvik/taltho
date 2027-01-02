// node test/speech.mjs [directory of mono 16 kHz Float32 {nl,en,de,fr,es}.pcm files]
// Local only. No microphone, provider or AI calls.
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {join} from 'node:path';
import {setImmediate as tick} from 'node:timers/promises';
import '../ios/Smidvi/TinyASR/recognizer.js';
import {localSpeech} from '../web/static/settings/dictation.js';

const assets=new URL('../ios/Smidvi/TinyASR/',import.meta.url);
const read=async file=>new Uint8Array(await readFile(new URL(file,assets))).buffer;
await assert.rejects(openTinyASR('unknown',read),/language/);
for(const language of ['en','nl','de','fr','es']){
  const decode=await openTinyASR(language,read);
  assert.equal(decode(new Float32Array(32000)),'');
  assert.throws(()=>decode(new Float32Array(960001)),/length/);
  if(process.argv[2]){
    const pcm=await readFile(join(process.argv[2],language+'.pcm'));
    assert(decode(new Float32Array(new Uint8Array(pcm).buffer)).length>0);
  }
  console.log(language,'ok');
}

let input,worker,openMic;
globalThis.document={documentElement:{lang:'fr'}};
Object.defineProperty(navigator,'mediaDevices',{value:{getUserMedia:()=>openMic()}});
globalThis.AudioContext=class {
  sampleRate=48000;
  audioWorklet={addModule:async()=>{}};
  resume(){}
  async close(){this.state='closed'}
  createMediaStreamSource(){return {connect:node=>node}}
};
globalThis.AudioWorkletNode=class {
  constructor(){input=this.port={}}
  connect(){}
  disconnect(){}
};
globalThis.Worker=class {
  constructor(){worker=this}
  postMessage(message){this.message=message}
  terminate(){this.stopped=true}
};
const engine=localSpeech();
let events=[],stops=0;
const stream=()=>{const track={readyState:'live',stop:()=>stops++};return {getAudioTracks:()=>[track],getTracks:()=>[track]}};
const record=(mode='dictate')=>engine.record({mode,started:()=>events.push('start'),processing:()=>events.push('processing'),
  done:text=>events.push(text),failed:model=>events.push(model?'model':'mic')});
openMic=async()=>{throw Error('denied')};
record();await tick();assert.deepEqual(events,['mic']);
events=[];
let grant;
openMic=()=>new Promise(r=>grant=r);
const early=record();
await tick();early.abort();grant(stream());await tick();
assert.equal(stops,1);assert.deepEqual(events,[]);
openMic=async()=>stream();
const cancelled=record();await tick();
input.onmessage({data:new Float32Array(2048)});
cancelled.stop();
assert.equal(stops,2);
assert.equal(worker.message.language,'fr');
cancelled.abort();assert(worker.stopped);
worker.onmessage({data:{text:'discard'}});
assert.deepEqual(events,['start','processing']);
events=[];
record('auto');await tick();
input.onmessage({data:new Float32Array(9600).fill(0.1)});
input.onmessage({data:new Float32Array(58000)});
assert.equal(stops,3);
worker.onmessage({data:{text:'bonjour'}});
assert.deepEqual(events,['start','processing','bonjour']);
events=[];
record();await tick();
input.onmessage({data:new Float32Array(60*48000)});
assert.equal(stops,4);
worker.onmessage({data:{error:true}});
assert.deepEqual(events,['start','processing','model']);
engine.dispose();
console.log('permission, cancellation, endpoint, time limit and failure ok');
