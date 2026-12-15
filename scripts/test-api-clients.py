#!/usr/bin/env python3
"""Static route/schema/example parity plus actual cURL transport against a loopback stub.
The stub is NOT Notes, Rauthy, Postgres, Postman or Bruno qualification.
"""
import importlib.util
import json
import re
from pathlib import Path
import tempfile
import threading
import unittest
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlsplit

ROOT=Path(__file__).resolve().parents[1]
def load(name):
    spec=importlib.util.spec_from_file_location(name,ROOT/'scripts'/f'{name}.py');m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m);return m
G=load('generate-api-clients'); API=load('api-example')

def route_inventory(text):
    # These router registrations use literal paths and handler identifiers; isolate
    # each complete argument expression rather than assuming one source line.
    actual=set()
    for match in re.finditer(r'\.route\s*\(\s*"([^"\n]+)"\s*,',text):
        start=match.end(); depth=1; end=start
        while end<len(text) and depth:
            if text[end]=='(':depth+=1
            elif text[end]==')':depth-=1
            end+=1
        if depth:raise ValueError('Unbalanced route registration')
        for method in re.findall(r'\b(get|post|put|patch|delete|head)\s*\(',text[start:end-1]):
            actual.add((match[1],method))
            if method=='get':actual.add((match[1],'head'))
    return actual

class Contracts(unittest.TestCase):
    def test_route_inventory(self):
        actual=set()
        for name in ['src/lib.rs','src/accounts/mod.rs','src/api_docs.rs']:
            actual.update(route_inventory((ROOT/name).read_text()))
        declared={(p,m) for p,v in G.SPEC['paths'].items() for m in v}
        self.assertEqual(actual,declared)
        self.assertEqual(len(declared),127)
        ids=[r['operationId'] for r in G.inventory()];self.assertEqual(len(ids),len(set(ids)))
        for p,methods in G.SPEC['paths'].items():
            for m,o in methods.items():
                self.assertEqual(bool(o['security']),p.startswith('/api/v1/'))
                self.assertEqual(set(re.findall(r'\{(\w+)\}',p)),{a['name'] for a in o.get('parameters',[]) if a['in']=='path' and a.get('required')})
                for code,response in o['responses'].items():
                    if m=='head' or code=='204':self.assertNotIn('content',response)
    def test_multiline_route_inventory(self):
        text='Router::new().route(\n "/a",\n get(a).post(b).layer(Limit::max(10)),\n).route("/b", delete(c))'
        self.assertEqual(route_inventory(text),{('/a','get'),('/a','head'),('/a','post'),('/b','delete')})
    def test_generated_artifacts(self):
        for p,content in G.outputs().items():self.assertEqual((ROOT/p).read_bytes(),content.encode('utf-8'),p)
        manifest=API.OPS;self.assertEqual(len(manifest),127)
        pm=json.loads((ROOT/'api-clients/postman/Notes-Service.postman_collection.json').read_text()); self.assertEqual({i['name'] for f in pm['item'] for i in f['item']},set(manifest))
        self.assertEqual({p.stem for p in (ROOT/'api-clients/bruno').rglob('*.bru') if p.parent.name!='environments'},set(manifest))
        env=json.loads((ROOT/'api-clients/postman/Local.postman_environment.json').read_text());self.assertTrue(all(not v['value'] for v in env['values'] if v['type']=='secret'))
    def test_json_schemas(self):
        from jsonschema import Draft202012Validator, FormatChecker
        for name,schema in G.SCHEMAS.items(): Draft202012Validator.check_schema(schema)
        for row in G.inventory():
            if row['example'] is not None:
                schema=row['contract']['requestBody']['content']['application/json']['schema']
                full={**schema,'components':G.SPEC['components']}
                Draft202012Validator(full,format_checker=FormatChecker()).validate(row['example'])
        def refs(obj):
            if isinstance(obj,dict):
                if '$ref' in obj:
                    ref=obj['$ref'];self.assertTrue(ref.startswith('#/components/schemas/'));self.assertIn(ref.rsplit('/',1)[1],G.SCHEMAS)
                for v in obj.values():refs(v)
            elif isinstance(obj,list):
                for v in obj:refs(v)
        refs(G.SPEC)

class Handler(BaseHTTPRequestHandler):
    def log_message(self,*args): pass
    def reply(self,code,payload=b''):
        self.send_response(code);self.send_header('Content-Length',str(len(payload)));self.end_headers()
        if self.command!='HEAD':self.wfile.write(payload)
    def do_GET(self):
        if self.path=='/health/live':return self.reply(200,b'{"status":"live"}')
        if self.headers.get('Authorization')!='Bearer stub-token':return self.reply(401,b'{}')
        q=parse_qs(urlsplit(self.path).query);self.reply(200,json.dumps(q).encode())
    def do_HEAD(self):self.reply(200,b'ignored')
    def do_PATCH(self):
        body=self.rfile.read(int(self.headers['Content-Length']));self.reply(200,body)
    def do_POST(self):
        body=self.rfile.read(int(self.headers['Content-Length']));self.reply(201,json.dumps({'multipart':b'fixture bytes' in body and b'name="file"' in body}).encode())

class Transport(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.server=ThreadingHTTPServer(('127.0.0.1',0),Handler);cls.thread=threading.Thread(target=cls.server.serve_forever,daemon=True);cls.thread.start();cls.base=f'http://127.0.0.1:{cls.server.server_port}'
    @classmethod
    def tearDownClass(cls):cls.server.shutdown();cls.server.server_close();cls.thread.join()
    def test_liveness_head_and_denial(self):
        self.assertEqual(API.run_example('getLiveness',{},None,self.base)[0],200)
        self.assertEqual(API.call('HEAD','/health/live',base=self.base),(200,b''))
        self.assertEqual(API.run_example('getProfile',{},None,self.base,expected=[401],unauthenticated=True)[0],401)
    def test_query_encoding(self):
        code,data=API.run_example('searchResources',{'query':'café & tea + 50%'},'stub-token',self.base)
        self.assertEqual(json.loads(data),{'q':['café & tea + 50%']})
    def test_json_version_and_write_guard(self):
        values={'noteId':G.UUID,'expectedVersion':'12'}
        with self.assertRaises(ValueError):API.run_example('updateNote',values,'stub-token',self.base)
        _,data=API.run_example('updateNote',values,'stub-token',self.base,allow_write=True)
        self.assertEqual(json.loads(data)['expectedVersion'],12)
        with self.assertRaises(ValueError):API.call('GET','/x','stub-token\nheader: malicious',base=self.base)
    def test_upload(self):
        with tempfile.TemporaryDirectory(prefix='path with space ') as d:
            f=Path(d)/'a,b.txt';f.write_bytes(b'fixture bytes')
            _,data=API.run_example('uploadAttachment',{'noteId':G.UUID,'expectedVersion':'1','filePath':str(f)},'stub-token',self.base,allow_write=True)
            self.assertTrue(json.loads(data)['multipart'])

if __name__=='__main__':unittest.main()
