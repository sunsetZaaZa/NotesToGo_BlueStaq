#!/usr/bin/env python3
"""Seed or verify a disposable real-service backup fixture. Never stores access tokens."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import tempfile
import uuid

spec = importlib.util.spec_from_file_location('api_example', Path(__file__).with_name('api-example.py'))
api = importlib.util.module_from_spec(spec); spec.loader.exec_module(api)


def check(condition, message):
    if not condition:
        raise RuntimeError(message)


def request(base, token, method, path, expected=200, *, body=None, query=None, file=None, binary=False):
    status, data = api.call(method, path, token, base=base, body=body, query=query, file=file)
    check(status == expected, f'{method} expected HTTP {expected}, got {status}')
    return data if binary else json.loads(data) if data else None


def identities(base, a, b):
    users = [request(base, t, 'GET', '/api/v1/users/me')['id'] for t in (a,b)]
    check(users[0] != users[1], 'Two distinct users required')
    return users


def seed(base, a, b):
    users = identities(base,a,b)
    prefix = 'backup-fixture-' + uuid.uuid4().hex
    root = request(base,a,'POST','/api/v1/collections',201,body={'name':prefix})
    def create(suffix):
        return request(base,a,'POST','/api/v1/notes',201,body={'title':prefix+' '+suffix,'contentFormat':'plain_text','contentSchemaVersion':1,'content':{'text':prefix+' '+suffix},'collectionId':root['id']})
    active, revoked = create('active'), create('revoked')
    p = '/api/v1/notes/'+active['id']; rp = '/api/v1/notes/'+revoked['id']
    original = request(base,a,'GET',p+'/revisions/1')
    updated = request(base,a,'PATCH',p,body={'title':prefix+' updated','expectedVersion':active['version']})
    with tempfile.TemporaryDirectory() as d:
        f = Path(d)/'fixture.bin'; f.write_bytes((prefix+'\nattachment').encode())
        attachment = request(base,a,'POST',p+'/attachments',201,query={'expectedVersion':updated['version']},file=f)
        checksum = hashlib.sha256(f.read_bytes()).hexdigest()
    def share(path):
        return request(base,a,'POST',path+'/shares',201,body={'recipients':[{'userId':users[1],'permissions':{'read':True,'readHistory':True}}]})
    live_share = share(p); dead_share = share(rp)
    request(base,a,'DELETE','/api/v1/shares/'+dead_share['id'],204,query={'expectedVersion':dead_share['version']})
    fixture = {'format':1,'users':users,'collection':root['id'],'active':active['id'],'revoked':revoked['id'],'share':live_share['id'],'attachment':attachment['id'],'sha256':checksum,
               'current':request(base,a,'GET',p),'revision':original}
    verify(base,a,b,fixture)
    return fixture


def verify(base,a,b,f):
    check(f['format']==1,'Unknown fixture version')
    check(identities(base,a,b)==f['users'],'Restored identity mapping differs; use original accounts with fresh tokens')
    request(base,None,'GET','/health/ready')
    p='/api/v1/notes/'+f['active']; rp='/api/v1/notes/'+f['revoked']
    request(base,a,'GET','/api/v1/collections/'+f['collection'])
    current=request(base,a,'GET',p); shared=request(base,b,'GET',p)
    for key in ('id','title','content','contentFormat','contentSchemaVersion','version'):
        check(current[key]==f['current'][key] and shared[key]==current[key],'Restored note content/version differs')
    check(request(base,b,'GET',p+'/revisions/1')==f['revision'],'Restored historical snapshot differs')
    grant=request(base,a,'GET','/api/v1/shares/'+f['share'])
    check(any(r['userId']==f['users'][1] and r['permissions']['read'] and not r['permissions']['share'] for r in grant['recipients']),'Restored active share differs')
    request(base,b,'GET',rp,404)
    request(base,a,'GET',rp)
    request(base,b,'PATCH',p,403,body={'title':'not permitted','expectedVersion':current['version']})
    data=request(base,b,'GET','/api/v1/attachments/'+f['attachment']+'/content',binary=True)
    check(hashlib.sha256(data).hexdigest()==f['sha256'],'Restored file bytes differ')
    print('PASS: fresh authenticated identities, live and revoked grants, note, historical revision and attachment bytes')


def main():
    os.umask(0o077)
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('operation',choices=['seed','verify']);p.add_argument('--fixture',required=True,type=Path);p.add_argument('--disposable',action='store_true',required=True);args=p.parse_args()
    a=os.environ.get('NOTES_ACCESS_TOKEN_A');b=os.environ.get('NOTES_ACCESS_TOKEN_B');base=os.environ.get('NOTES_BASE_URL','http://127.0.0.1:8080')
    try:
        check(a and b and a!=b,'Two distinct real access tokens required')
        if args.operation=='seed':
            check(not args.fixture.exists() and not args.fixture.is_symlink(),'Use a new private fixture file')
            fixture=seed(base,a,b)
            with args.fixture.open('x',encoding='utf-8') as out: json.dump(fixture,out,indent=2);out.write('\n')
        else:
            verify(base,a,b,json.loads(args.fixture.read_text(encoding='utf-8')))
    except (OSError,RuntimeError,ValueError,KeyError,TypeError):
        p.exit(1,'Fixture failed; inspect disposable deployment privately. No token or response body printed.\n')

if __name__=='__main__': main()
