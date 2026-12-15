#!/usr/bin/env python3
"""Run an explicit OpenAPI example with cURL, without placing tokens in argv."""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
from urllib.parse import quote, urlencode, urlsplit

ROOT = Path(__file__).resolve().parents[1]
OPS = json.loads((ROOT/'api-clients/curl/operations.json').read_text())
PLACEHOLDER = re.compile(r'\{\{(\w+)\}\}')


def base_url(value):
    u = urlsplit(value)
    if not u.hostname or u.username or u.password or u.path not in ('','/') or u.query or u.fragment:
        raise ValueError('Use only the API origin as baseUrl')
    if u.scheme != 'https' and not (u.scheme == 'http' and u.hostname in ('127.0.0.1','localhost','::1')):
        raise ValueError('Plain HTTP is allowed only for loopback development')
    return value.rstrip('/')


def curl_config_line(key, value):
    if any(ord(c)<32 or ord(c)==127 for c in value): raise ValueError('Invalid cURL configuration value')
    return key+' = "'+value.replace('\\','\\\\').replace('"','\\"')+'"\n'


def call(method, path, token=None, *, base='http://127.0.0.1:8080', query=None, body=None, file=None, timeout=150, check_headers=False):
    """Return status, raw response. Never print cURL errors or token-bearing configuration."""
    url=base_url(base)+path+('?' + urlencode(query) if query else '')
    if not path.startswith('/') or path.startswith('//') or '?' in path or '#' in path: raise ValueError('Invalid path')
    with tempfile.TemporaryDirectory(prefix='notes-api-') as d:
        out=Path(d)/'response'; cmd=['curl','--disable','--config','-','--globoff','--noproxy','localhost,127.0.0.1,::1','--silent','--show-error','--max-time',str(timeout),'--output',str(out),'--write-out','%{http_code}']
        cmd+=['--head'] if method=='HEAD' else ['--request',method]
        headers_file=Path(d)/'headers'
        if check_headers: cmd+=['--dump-header',str(headers_file)]
        cfg=curl_config_line('url',url)
        if token: cfg+=curl_config_line('header','Authorization: Bearer '+token)
        if body is not None:
            inp=Path(d)/'request.json';inp.write_text(json.dumps(body,ensure_ascii=False),encoding='utf-8')
            cfg+=curl_config_line('header','Content-Type: application/json')+curl_config_line('data-binary','@'+str(inp))
        if file is not None:
            # Copy to an ordinary path to avoid interpreting arbitrary multipart syntax in a user filename.
            import shutil
            source=Path(file)
            if not source.is_file() or source.stat().st_size>25*1024*1024: raise ValueError('Select a regular file no larger than 25 MiB')
            tmp=Path(d)/'upload.bin'; shutil.copyfile(source,tmp)
            cfg+=curl_config_line('form','file=@"'+str(tmp).replace('\\','\\\\').replace('"','\\"')+'";filename=upload.bin')
        result=subprocess.run(cmd,input=cfg.encode('utf-8'),capture_output=True,check=False)
        if result.returncode: raise RuntimeError(f'cURL transport failed (exit {result.returncode}); no credentials printed')
        if check_headers:
            # Last header block is the response, not a proxy CONNECT or 100 Continue.
            blocks=re.split(rb'\r?\n\r?\n',headers_file.read_bytes().strip())
            block=blocks[-1]
            request_ids=re.findall(rb'(?im)^x-request-id:[ \t]*([^\r\n]+)',block)
            if len(request_ids)!=1 or not re.fullmatch(rb'[0-9a-fA-F]{8}(?:-[0-9a-fA-F]{4}){3}-[0-9a-fA-F]{12}',request_ids[0].strip()):
                raise RuntimeError('Missing or invalid X-Request-Id')
        return int(result.stdout), b'' if method=='HEAD' else out.read_bytes()


def run_example(ident, values, token, base, body_file=None, allow_write=False, expected=None, unauthenticated=False, extra_query=None):
    op=OPS[ident]
    if op['method'] not in ('GET','HEAD') and not allow_write: raise ValueError('Explicit --allow-write required; use disposable data')
    if op['authenticated'] and not token and not unauthenticated: raise ValueError('Set NOTES_ACCESS_TOKEN in your local environment')
    def value(name):
        v=values.get(name)
        if not v or v=='REPLACE_ME': raise ValueError('Supply --set '+name+'=VALUE')
        return v
    def replace(text, encode=False): return PLACEHOLDER.sub(lambda m:quote(value(m[1]),safe='') if encode else value(m[1]),text)
    path=replace(op['path'],True); query={k:replace(v) for k,v in op['query'].items()}
    query.update(extra_query or {})
    if body_file:
        if op['body'] is None: raise ValueError('Operation does not accept JSON')
        body=json.loads(Path(body_file).read_text(encoding='utf-8-sig'))
    elif op['body']:
        # Fill JSON placeholders with JSON encoding to prevent string interpolation injection.
        text=re.sub(r'"\{\{(\w+)\}\}"',lambda m:json.dumps(value(m[1])),op['body'])
        text=re.sub(r'\{\{expectedVersion\}\}',lambda m:str(int(value('expectedVersion'))),text)
        body=json.loads(text)
    else: body=None
    code,data=call(op['method'],path,token if op['authenticated'] and not unauthenticated else None,base=base,query=query,body=body,file=value('filePath') if op['multipart'] else None)
    if code not in (expected or op['success']): raise RuntimeError(f'{ident}: unexpected HTTP {code}')
    return code,data


def main():
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('operation',choices=OPS);parser.add_argument('--set',action='append',default=[],metavar='NAME=VALUE');parser.add_argument('--body-file');parser.add_argument('--query',action='append',default=[],metavar='NAME=VALUE',help='Add or override a documented query parameter');parser.add_argument('--allow-write',action='store_true');parser.add_argument('--expect',type=int,action='append');parser.add_argument('--unauthenticated',action='store_true');parser.add_argument('--output',help='Write response bytes to a NEW file; use for downloads.');args=parser.parse_args()
    values={'asset':'init.js','query':'database'}
    try:
        for item in args.set:
            k,v=item.split('=',1);values[k]=v
        token=os.environ.get('NOTES_ACCESS_TOKEN');base=os.environ.get('NOTES_BASE_URL','http://127.0.0.1:8080')
        status,data=run_example(args.operation,values,token,base,args.body_file,args.allow_write,args.expect,args.unauthenticated,dict(item.split('=',1) for item in args.query))
        print(f'HTTP {status}',file=__import__('sys').stderr)
        if args.output:
            fd=os.open(args.output,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
            with os.fdopen(fd,'wb') as f:f.write(data)
        elif args.operation=='downloadAttachment': print('Binary response omitted; use --output to save it.')
        elif args.operation=='createInvitation': print('Invitation response withheld (contains one-time token); use --output with a private file or a trusted interactive client.')
        elif data: print(data.decode('utf-8',errors='replace'))
    except (ValueError,RuntimeError,OSError) as e: parser.exit(1,f'Example failed: {e}\n')
if __name__=='__main__': main()
