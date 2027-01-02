// One recognizer per language. Both the browser worker and iOS supply local assets.
// The only input to transcribe() is mono 16 kHz Float32 audio, at most 60 seconds.
globalThis.openTinyASR = async function (language, read) {
  const packs = {en:'en-ru-uk', nl:'nl-sv-no-da-is-af', fr:'fr-de', de:'fr-de', es:'en-es-it-pt'};
  if (!Object.hasOwn(packs, language)) throw Error('language');
  const wasm = await WebAssembly.instantiate(await read('tinyasr.wasm'), {
    env: {now: () => performance.now() / 1000}
  });
  const x = wasm.instance.exports;
  function put(bytes) {
    const ptr = x.tinyasr_alloc(bytes.byteLength);
    new Uint8Array(x.memory.buffer, ptr, bytes.byteLength).set(bytes);
    return ptr;
  }
  async function unpack(file) {
    const stream = new Response(await read(file)).body.pipeThrough(new DecompressionStream('gzip'));
    const bytes = new Uint8Array(await new Response(stream).arrayBuffer());
    return [put(bytes), bytes.byteLength];
  }
  const model = await unpack(packs[language] + '.tzf.pack');
  const vad = await unpack('silero_vad.onnx.pack');
  const err = x.tinyasr_alloc(512);
  const loaded = x.tinyasr_load(...model, ...vad, err, 512);
  x.tinyasr_dealloc(...model);
  x.tinyasr_dealloc(...vad);
  if (!loaded) throw Error('model');
  const code = put(new TextEncoder().encode(language + '\0'));
  return function transcribe(pcm) {
    if (!pcm.length) return '';
    if (pcm.length > 960000) throw Error('length');
    const file = x.tinyasr_file_new(loaded, code, 1, err, 512);
    if (!file) throw Error('file');
    let text = '';
    function drain() {
      for (let p; (p = x.tinyasr_file_next(file));) {
        const view = new Uint8Array(x.memory.buffer, p);
        const line = new TextDecoder().decode(view.subarray(0, view.indexOf(0)));
        for (const word of JSON.parse(line)) {
          if (text && !word.join && !text.endsWith('\n') && !word.text.startsWith('\n')) text += ' ';
          text += word.text;
        }
      }
    }
    try {
      for (let i = 0; i < pcm.length; i += 80000) {
        const chunk = pcm.subarray(i, i + 80000);
        const p = put(new Uint8Array(chunk.buffer, chunk.byteOffset, chunk.byteLength));
        try { x.tinyasr_file_push(file, p, chunk.length); }
        finally { x.tinyasr_dealloc(p, chunk.byteLength); }
        drain();
      }
      x.tinyasr_file_finish(file);
      drain();
      return text.trim();
    } finally { x.tinyasr_file_free(file); }
  };
};
