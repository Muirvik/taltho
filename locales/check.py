"""Extract paired UI copy and verify the checked-in offline dictionaries."""
from pathlib import Path
import re, json, sys, collections
root = Path(__file__).resolve().parents[1]
langs = ('de','fr','es')
def scan():
    result = collections.defaultdict(set)
    quoted = r'"((?:[^"\\]|\\.)*)"'
    single = r"'((?:[^'\\]|\\.)*)'"
    def add(kind,en):
        en=en.replace('\\"','"').replace("\\'","'").replace('\\n','\n')
        en=en.replace('\\\\','\\')
        if en and re.search('[a-zA-Z]',en):
            result[kind].add(en)
    for folder,pattern,kind in [('web/src','*.rs','web'),('desktop/src','*.rs','desktop'),('ios/Smidvi','**/*.swift','ios'),('web/static/settings','*.js','js'),('web/static','*.js','js')]:
        for f in (root/folder).glob(pattern):
            s=f.read_text().split('#[cfg(test)]')[0]
            q=single if kind=='js' else quoted
            for nl,en in re.findall(r'\b(?:t|setStatus|fail|translate|boot_status|boot_fail)\(\s*'+q+r'\s*,\s*'+q,s):
                if not nl.strip() or not en.strip():
                    sys.exit(f"Empty source translation in {f.relative_to(root)}: {en or nl}")
                if sorted(re.findall(r'\{\d+\}',nl)) != sorted(re.findall(r'\{\d+\}',en)):
                    sys.exit(f"Numbered placeholders differ in {f.relative_to(root)}: {en}")
                add(kind,en)
            # boot.js shows these, before the web app is there.
            for en in re.findall(r'\bboot_(?:status|fail)\(\s*'+quoted+r'\s*,\s*'+quoted,s):add('js',en[1])
            if f.name=='programs.rs':
                for en in re.findall(r'status\.explanation_en\s*=\s*(?:format!\(\s*)?'+quoted,s):add(kind,en)
            if kind=='js':
                for en in re.findall(r"\bnum\('[a-z_]+',\s*"+single+r'\s*,\s*'+single,s):
                    add(kind,en[1])
                for _,en in re.findall(r"\byes\('[^']+',\s*"+q+r'\s*,\s*'+q,s):
                    add(kind,en)
                if f.name=='index.js':
                    for _,en in re.findall(r"\['[a-z_]+',"+q+','+q+',',s.split('const menus=')[-1].split(']];')[0]):add(kind,en)
                for _,en in re.findall(r'\b(?:t|setStatus|fail)\(\s*'+quoted+r'\s*,\s*'+quoted,s):add(kind,en)
            if f.name=='words.rs':
                detail_body=s.split('fn detail(')[1].split('_ => return text')[0]
                for arm in re.findall(r'((?:"[^"\n]+"\s*\|\s*)*"[^"\n]+")\s*=>',detail_body):
                    for en in re.findall(r'"([^"\n]+)"',arm):
                        add(kind,en)
            for en in re.findall(r'\b(?:en|says_en|saysEn|voiceEn|hint_en|command_en|explanation_en):\s*'+quoted,s):add(kind,en)
    for en in re.findall(r'^\s*\w+: '+quoted,(root/'desktop/dist/app.js').read_text().split('    en: {')[1].split('  };')[0],re.M):add('wizard',en)
    for item in ["Mon","Tue","Wed","Thu","Fri","Sat","Sun","Automatic","None","Glasses","Sunglasses","Cap","Beanie","Crown","Wizard hat","Top hat","Bow tie","Flower","Cowboy hat","Headphones","Antenna","Robot","Light","Dark","Server","Language"]:
        add("web",item)
    for name in ['index.js','personal.js','admin.js','guide.js','flows.js']:
        p=root/'web/static/settings'/name
        for group in re.findall(r"choices\(\[.*?\],\s*\[([^\]]+)\]",p.read_text(),re.S):
            for item in re.findall(single,group):add('js',item)
    return result
def check_literals():
    # Keep product names, keyboard shortcuts, protocols and examples literal.
    patterns = [
        ('ios/Smidvi', '**/*.swift',
         r'\b(?:Text|Button|Label|Section|Toggle|Picker|navigationTitle|accessibilityLabel|TextField|SecureField)\(\s*"([A-Za-z][^"\n]*)"',
         {'Cc','OK','IMAP','SMTP','URL (https://...)','Gemini Live',r'Proxy: \(profile.proxy)',
          'Google','Gmail','Google Calendar','Google Drive','Enter','Ctrl / ⌘ + Enter',
          'Ctrl+K','SSH','Smidvi','https://smidvi.example.com','ABCD-EFGH','Sam'}),
        ('web/src','**/*.rs',r'(?:aria-label=|placeholder=| title=)"([A-Za-z][^"\n]*)"',
         {'XXXX-XXXX','qwen3-coder-plus','server.example','SSH'}),
        ('web/src','**/*.rs',r'<(?:span|label|h1|h2|b|p|legend)>([A-Z][a-z][^<{\n]*)</',{'Smidvi'}),
        ('web/static/settings','[!i]*.js',r"""(?:\[|,)\['[a-z_]+','([A-Z][A-Za-z -]+)'""",{'Proxy','Crypto','URL','Enter','Nederlands','English','Deutsch'}),
        ('web/static/settings','**/*.js',r"""\b(?:button|section|input|note|report)\(\s*['"]([A-Za-z][^'"\n]*)['"]""",
         {'Cc','Gemini Live','IMAP','SMTP'}),
    ]
    for folder,pattern,regex,allowed in patterns:
        for path in (root/folder).glob(pattern):
            text=path.read_text().split('#[cfg(test)]')[0]
            for match in re.finditer(regex,text):
                if match[1] not in allowed:
                    line=text.count('\n',0,match.start())+1
                    sys.exit(f"Untranslated label in {path.relative_to(root)}:{line}. Use t(nl, en).")

def check_platforms():
    # Standalone installers and native permissions do not use the UI dictionary.
    nsi=(root/'packaging/windows/installer.nsi').read_text()
    groups=collections.defaultdict(list)
    for name, lang in re.findall(r'^LangString\s+(\S+)\s+\$\{LANG_(\w+)\}\s+"[^"\n]+"',nsi,re.M):
        groups[name].append(lang)
    if not groups or set(groups)!=set(re.findall(r'^LangString\s+(\S+)',nsi,re.M)):
        sys.exit("Empty Windows translation")
    for name, langs in groups.items():
        if sorted(langs)!=['DUTCH','ENGLISH','FRENCH','GERMAN','SPANISH']:
            sys.exit('Incomplete Windows translations: '+name)
    privacy=set()
    for lang in ('en','nl','de','fr','es'):
        source=(root/f'ios/Smidvi/{lang}.lproj/InfoPlist.strings').read_text()
        keys=re.findall(r'^"(\w+)"\s*=\s*"[^"\n]+";',source,re.M)
        if lang=='en':
            privacy=set(keys)
        if not privacy or sorted(privacy)!=sorted(keys):
            sys.exit('Check InfoPlist.strings for '+lang)
    sh=(root/'install.sh').read_text().replace('\\\n',' ')
    sh=re.sub(r'\$\(\[[^\n)]*\)', 'VALUE',sh)
    for m in re.finditer(r'(?:^|(?:then|else|\))\s+|\$\(|\|\||&&|;)\s*(?:say|die|head_|agree|t)\s+(?=")',sh,re.M):
        if sh.startswith('"$@"', m.end()): continue
        args=re.match(r'(?:[ \t]*"(?:[^"\\]|\\.)+"){5}',sh[m.end():])
        if not args:
            sys.exit('Check five installer languages near '+sh[m.end():m.end()+56])

if __name__=='__main__':
    check_literals()
    check_platforms()
    data=scan()
    print({k:len(v) for k,v in data.items()})
    if '--extract' in sys.argv:
        print(json.dumps(sorted(set.union(*data.values())),ensure_ascii=False))

def render(data, catalog, write=False):
    expected=set.union(*data.values())
    missing=expected-catalog.keys()
    if missing:
        sys.exit("Missing translations:\n"+"\n".join(sorted(missing)))
    tokens=lambda text: sorted(re.findall(r'\{[^{}]*\}',text))
    def edges(s):
        return (s[:len(s)-len(s.lstrip())],s[len(s.rstrip()):])
    protected = re.compile(
        r"\b(?:sudo|Docker|Smidvi|Codex|Claude|npm|SSH|MCP|API|ACP|CSV|URL|QR|SMTP|"
        r"IMAP|Markdown|GitHub|WebSocket|POST)\b|NAME=value|smidvi (?:boxes|link|update)|"
        r"utm_source=smidvi|keys/vault\.key|%USERPROFILE%\\\.local\\bin|SKILL\.md"
    )
    def valid(source, value):
        return (
            isinstance(value, str) and value.strip()
            and set(protected.findall(source)).issubset(protected.findall(value))
            and edges(value) == edges(source)
            and source.count(" > ") == value.count(" > ")
            and tokens(value) == tokens(source)
            and not re.search(r"&(?:quot|amp|lt|gt);", value)
            and not re.search('[\u2013\u2014\ufffd\u2581]',value)
        )
    errors=[]
    for source,values in catalog.items():
        if not isinstance(values,list) or len(values)!=len(langs):
            errors.append(source)
            continue
        for lang,value in zip(langs,values):
            if not valid(source,value):
                errors.append(f"{lang}: {source}")
    if errors:sys.exit("Invalid translations:\n"+"\n".join(errors))
    def output(path,s):
        p=root/path
        if write:
            if not p.is_file() or p.read_text()!=s: p.write_text(s)
        elif not p.is_file() or p.read_text()!=s:sys.exit("Outdated "+path+". Run python3 locales/check.py --write")
    def table(labels):
        return {lang:{k:catalog[k][i] for k in sorted(labels)} for i,lang in enumerate(langs)}
    def dump(x):return json.dumps(x,ensure_ascii=False,indent=2)+'\n'
    output('ios/Smidvi/Translations.json',dump(table(data['ios']|data['web'])))
    for path,labels in [('desktop/dist/locales.js',data['wizard']|data['desktop']|{'Language'}|data['js']),('web/static/locales.js',data['js'])]:
        output(path,"""// Generated by locales/check.py. Use only for interface text.
(function () {
  const strings = """+dump(table(labels)).strip()+""";
  window.smidviText = (lang, nl, en) => {
    if (lang === 'nl') return nl;
    const entries = strings[lang];
    return entries && Object.hasOwn(entries,en) ? entries[en] : en;
  };
})();
""")
    print(f'{len(expected)} interface strings checked for {", ".join(langs)}')
if __name__=='__main__' and '--extract' not in sys.argv:
    def unique(pairs):
        table = {}
        for key, value in pairs:
            if key in table:
                sys.exit("Duplicate translation: "+key)
            table[key] = value
        return table
    render(data,json.loads((root/'locales/catalog.json').read_text(),object_pairs_hook=unique),'--write' in sys.argv)
