#!/usr/bin/env python3
"""Generate deterministic, secret-free API clients and the full reference from OpenAPI."""
import argparse
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SPEC = json.loads((ROOT / 'docs/openapi.json').read_text())
SCHEMAS = SPEC['components']['schemas']
UUID = '11111111-1111-4111-8111-111111111111'
# Variables are deliberately empty for IDs, tokens and versions in shipped environments.
DEFAULTS = {'baseUrl':'http://127.0.0.1:8080','accessToken':'','noteId':'','collectionId':'','teamId':'','shareId':'','tagId':'','attachmentId':'','trashId':'','userId':'','inviteId':'','grantId':'','expectedVersion':'','version':'','fromVersion':'','toVersion':'','invitationToken':'','query':'database','asset':'init.js','filePath':''}

def var(name): return '{{'+name+'}}'

def kind(path):
    if path.startswith('/health'): return 'Health'
    if path.startswith('/docs') or path == '/openapi.json': return 'Documentation'
    if path.startswith('/api/v1/identity') or '/users/' in path: return 'Identity and profiles'
    if '/teams' in path or '/team-invitations' in path: return 'Teams'
    if '/shares' in path or '/shared-' in path: return 'Sharing'
    if '/revisions' in path: return 'Revisions'
    if '/attachments' in path: return 'Attachments'
    if '/tags' in path or '/favorite' in path or '/pin' in path or '/trash' in path: return 'Organization'
    if '/search' in path: return 'Search'
    return 'Collections' if '/collections' in path else 'Notes'

def id_var(path):
    return {'notes':'noteId','collections':'collectionId','teams':'teamId','shares':'shareId','tags':'tagId','attachments':'attachmentId','trash':'trashId'}[path.split('/')[3]]

def parameter_var(path, name):
    if name == 'id': return id_var(path)
    if name == 'q': return 'query'
    return name

# Minimal valid examples; integers substituted as JSON numbers, never strings.
BODIES = {
 'ProfileUpdate':{'expectedVersion':1,'displayName':'Example profile'},
 'TeamCreate':{'name':'Example team','description':'Disposable API example'},
 'TeamUpdate':{'expectedVersion':1,'name':'Updated example team'},
 'RoleUpdate':{'expectedVersion':1,'role':'admin'},
 'OwnershipTransfer':{'expectedVersion':1,'userId':UUID},
 'InvitationCreate':{'targetUserId':UUID,'role':'member'},
 'InvitationAccept':{'token':'a'*64},
 'CollectionCreate':{'name':'Example collection'},
 'CollectionUpdate':{'expectedVersion':1,'name':'Renamed collection'},
 'CollectionMove':{'expectedVersion':1,'parentId':None},
 'CollectionRestore':{'expectedVersion':1},
 'CollectionDuplicate':{'expectedVersion':1},
 'NoteCreate':{'title':'Example note','contentFormat':'markdown','contentSchemaVersion':1,'content':{'text':'# Example\n\nDatabase requirements'}},
 'NoteUpdate':{'expectedVersion':1,'title':'Updated example note'},
 'NoteMove':{'expectedVersion':1,'collectionId':None},
 'NoteRestore':{'expectedVersion':1},
 'NoteDuplicate':{'expectedVersion':1},
 'ExpectedVersion':{'expectedVersion':1},
 'ShareCreate':{'recipients':[{'userId':UUID,'permissions':{'read':True,'edit':False,'share':False}}]},
 'ShareReplace':{'expectedVersion':1,'recipients':[{'userId':UUID,'permissions':{'read':True}}]},
 'ShareAdd':{'expectedVersion':1,'recipients':[{'userId':UUID,'permissions':{'read':True}}]},
 'ShareEdit':{'expectedVersion':1,'permissions':{'read':True,'edit':True,'share':False}},
 'TagLabel':{'label':'Example tag'},
 'TagAssignment':{'tagId':UUID,'expectedVersion':1},
}

def template_body(body):
    def visit(v):
        if isinstance(v,dict):
            return {k:var('expectedVersion') if k=='expectedVersion' else var('invitationToken') if k=='token' else var('userId') if k in ('userId','targetUserId') else var('tagId') if k=='tagId' else visit(x) for k,x in v.items()}
        if isinstance(v,list): return [visit(x) for x in v]
        return v
    return json.dumps(visit(body),indent=2,ensure_ascii=False).replace('"{{expectedVersion}}"','{{expectedVersion}}')

def inventory():
    for path, methods in SPEC['paths'].items():
        for method, op in methods.items():
            ident=op['operationId']; auth=bool(op['security']); url=path
            for a in op.get('parameters',[]):
                if a['in']=='path': url=url.replace('{'+a['name']+'}',var(parameter_var(path,a['name'])))
            query={a['name']:('true' if a['name']=='confirm' else var(parameter_var(path,a['name']))) for a in op.get('parameters',[]) if a['in']=='query' and a.get('required')}
            content=op.get('requestBody',{}).get('content',{}); body=None; example=None
            if 'application/json' in content:
                ref=content['application/json']['schema']['$ref'].split('/')[-1]; example=BODIES[ref]; body=template_body(example)
            success=[int(x) for x in op['responses'] if x.startswith('2')]
            yield {'operationId':ident,'method':method.upper(),'path':url,'query':query,'authenticated':auth,'body':body,'example':example,'multipart':'multipart/form-data' in content,'success':success,'group':kind(path),'description':op['description'],'rawPath':path,'contract':op}

def outputs():
    result={}; postman={}; bruno_seq=0; manifest={}; reference=['# Complete REST API reference','', 'Generated from [OpenAPI](openapi.json). See [API clients](API_CLIENTS.md) for setup. The 127 documented operations include HEAD and opt-in documentation. All examples are candidates until executed against real services. IDs and versions must be filled from actual authorized responses. Do not run destructive examples on real data.','']
    def save(path,obj): result[path]=json.dumps(obj,indent=2,ensure_ascii=False)+'\n'
    def block(s): return '\n'.join('  '+line for line in s.splitlines())
    for r in inventory():
        ident,method,path,query,auth,body,example,mp,success,group,desc,raw,op=(r[k] for k in ('operationId','method','path','query','authenticated','body','example','multipart','success','group','description','rawPath','contract'))
        manifest[ident]={k:r[k] for k in ('method','path','query','authenticated','body','multipart','success')}
        suffix=('?'+'&'.join(f'{k}={v}' for k,v in query.items())) if query else ''
        url=var('baseUrl')+path+suffix
        status=', '.join(map(str,success)); pm={'method':method,'header':[],'url':url,'description':desc+' Set required IDs and versions manually. Use disposable data. See API_CLIENTS.md.'}
        pm['auth']={'type':'bearer','bearer':[{'key':'token','value':var('accessToken'),'type':'string'}]} if auth else {'type':'noauth'}
        if body is not None:
            pm['header'].append({'key':'Content-Type','value':'application/json'}); pm['body']={'mode':'raw','raw':body,'options':{'raw':{'language':'json'}}}
        elif mp: pm['body']={'mode':'formdata','formdata':[{'key':'file','type':'file','src':''}]}
        js=[f'pm.test("Expected HTTP status", () => pm.expect(pm.response.code).to.be.oneOf({json.dumps(success)}));','pm.test("Request correlation ID", () => pm.expect(pm.response.headers.get("X-Request-Id")).to.match(/^[0-9a-f-]{36}$/i));']
        if method=='HEAD' or success==[204]: js.append('pm.test("No response body", () => pm.expect(pm.response.text()).to.eql(""));')
        pre=[]
        if method not in ('GET','HEAD'): pre=['if (pm.variables.get("allowWrites") !== "true") { pm.execution.skipRequest(); }']
        events=[{'listen':'test','script':{'type':'text/javascript','exec':js}}]
        if pre: events.insert(0,{'listen':'prerequest','script':{'type':'text/javascript','exec':pre}})
        postman.setdefault(group,[]).append({'name':ident,'request':pm,'event':events,'response':[]})
        bruno_seq+=1
        bru=f'meta {{\n  name: {ident}\n  type: http\n  seq: {bruno_seq}\n}}\n\n{method.lower()} {{\n  url: {url}\n  body: {"json" if body is not None else "multipart-form" if mp else "none"}\n  auth: {"bearer" if auth else "none"}\n}}\n'
        if auth: bru+='\nauth:bearer {\n  token: {{accessToken}}\n}\n'
        if body is not None: bru+='\nbody:json {\n'+block(body)+'\n}\n'
        if mp: bru+='\nbody:multipart-form {\n  file: @file({{filePath}})\n}\n'
        if pre: bru+='\nscript:pre-request {\n  if (bru.getEnvVar("allowWrites") !== "true") { throw new Error("Set allowWrites=true only on disposable data"); }\n}\n'
        bru+='\ntests {\n  test("Expected HTTP status", function() {\n    expect('+json.dumps(success)+').to.include(res.getStatus());\n  });\n  test("Request correlation ID", function() {\n    expect(res.getHeader("x-request-id")).to.match(/^[0-9a-f-]{36}$/i);\n  });\n}\n'
        result[f'api-clients/bruno/{group}/{ident}.bru']=bru
        reference += [f'## {method} `{raw}`', '', f'Operation: `{ident}`. {desc}', '', 'Authentication: '+('Rauthy bearer access token.' if auth else 'None.'),'']
        params=op.get('parameters',[])
        if params:
            reference+=['| Input | Location | Required | Schema |','|---|---|---|---|']
            for a in params:
                schema_text=json.dumps(a["schema"],ensure_ascii=False).replace("|","\\|")
                reference.append(f'| `{a["name"]}` | {a["in"]} | {"Yes" if a.get("required") else "No"} | `{schema_text}` |')
            reference+=['']
        if body is not None:
            schema=op['requestBody']['content']['application/json']['schema']['$ref'].split('/')[-1]; reference+=['Request body: [`'+schema+'`](#schema-'+schema.lower()+'). Example (replace placeholder IDs and current version):','','```json',json.dumps(example,indent=2,ensure_ascii=False),'```','']
            save(f'api-clients/curl/payloads/{ident}.json',example)
        elif mp: reference+=['Request body: multipart/form-data with one file field named `file`. Choose a local file in the client.','']
        reference+=['| Status | Meaning | Response schema |','|---|---|---|']
        for code,response in sorted(op['responses'].items()):
            schemata=[]
            for media,entry in response.get('content',{}).items():
                sch=entry.get('schema',{}); ref=sch.get('$ref'); schemata.append((f'[`{ref.split("/")[-1]}`](#schema-{ref.split("/")[-1].lower()})' if ref else '`'+json.dumps(sch,ensure_ascii=False).replace('|','\\|')+'`')+f' ({media})')
            reference.append(f'| {code} | {response["description"].replace("|","/")} | {"; ".join(schemata) or "No body"} |')
        variables=set(re.findall(r'\{\{(\w+)\}\}',path+suffix+(body or '')))
        if mp: variables.add('filePath')
        examples=' '.join('--set '+v+'=REPLACE_ME' for v in sorted(variables))
        reference+=['','Executable cURL wrapper (Bash: `python3`; PowerShell: `python`):','','```sh',f'python3 scripts/api-example.py {ident}'+(' '+examples if examples else '')+(' --allow-write' if method not in ('GET','HEAD') else ''),'```','']
    reference+=['## Schema catalog','', 'The full JSON Schemas below use local `#/components/schemas/...` references in the OpenAPI file. Rich-text semantic limits are additionally documented in NOTES.md.','']
    for name,schema in sorted(SCHEMAS.items()): reference += ['<a id="schema-'+name.lower()+'"></a>',f'### {name}','','```json',json.dumps(schema,indent=2,ensure_ascii=False),'```','']
    result['docs/API_REFERENCE.md']='\n'.join(reference).rstrip()+'\n'
    save('api-clients/curl/operations.json',manifest)
    save('api-clients/postman/Notes-Service.postman_collection.json',{'info':{'name':'Notes Service - manual operation examples','description':'Use a disposable deployment. Fill local variables and run one request at a time; never bulk-run mutation examples.','schema':'https://schema.getpostman.com/json/collection/v2.1.0/collection.json'},'item':[{'name':g,'item':items} for g,items in postman.items()]})
    env={**DEFAULTS,'allowWrites':'false'}
    save('api-clients/postman/Local.postman_environment.json',{'name':'Notes Service local (empty secrets)','values':[{'key':k,'value':v,'type':'secret' if k in ('accessToken','invitationToken') else 'default','enabled':True} for k,v in env.items()], '_postman_variable_scope':'environment'})
    save('api-clients/bruno/bruno.json',{'version':'1','name':'Notes Service manual examples','type':'collection','ignore':['node_modules','.git']})
    result['api-clients/bruno/environments/Local.bru']='vars {\n'+''.join(f'  {k}: {v}\n' if v else f'  {k}:\n' for k,v in env.items() if k not in ('accessToken','invitationToken'))+'}\nvars:secret [\n  accessToken,\n  invitationToken\n]\n'
    return result

def main():
    parser=argparse.ArgumentParser();parser.add_argument('--check',action='store_true');args=parser.parse_args(); stale=[]
    for path,value in outputs().items():
        p=ROOT/path; data=value.encode('utf-8')
        if args.check:
            if not p.exists() or p.read_bytes()!=data: stale.append(path)
        else: p.parent.mkdir(parents=True,exist_ok=True);p.write_bytes(data)
    if stale: raise SystemExit('Regenerate stale files: '+', '.join(stale))
    print('API client artifacts '+('match' if args.check else 'generated')+f' ({sum(len(x) for x in SPEC["paths"].values())} operations)')
if __name__=='__main__':main()
