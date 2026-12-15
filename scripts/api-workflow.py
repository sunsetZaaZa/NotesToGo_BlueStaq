#!/usr/bin/env python3
"""Real-service cURL acceptance workflow. Requires two actual Rauthy tokens and disposable data."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import tempfile
import uuid

spec=importlib.util.spec_from_file_location('api_example',Path(__file__).with_name('api-example.py'))
api=importlib.util.module_from_spec(spec);spec.loader.exec_module(api)


def workflow(base,a,b):
    if not __debug__: raise RuntimeError("Qualification must not run with Python assertions disabled")
    prefix='note13-'+uuid.uuid4().hex
    def req(method,path,actor=a,code=200,body=None,query=None,file=None,binary=False):
        status,data=api.call(method,path,actor,base=base,body=body,query=query,file=file)
        if status not in (code if isinstance(code,tuple) else (code,)):
            raise RuntimeError(f'{method} {path}: expected {code}, got {status}; no response contents logged')
        print(f'PASS {method} {path} -> {status}')
        return data if binary else json.loads(data) if data else None
    def v(path): return req('GET',path)['version']
    req('GET','/health/live',None);req('GET','/health/ready',None)
    req('GET','/api/v1/users/me',None,401)
    alice=req('GET','/api/v1/users/me');bob=req('GET','/api/v1/users/me',b)
    if alice['id']==bob['id']: raise RuntimeError('Two different application users required')
    team=req('POST','/api/v1/teams',code=201,body={'name':prefix})
    tp='/api/v1/teams/'+team['id']
    invite=req('POST',tp+'/invitations',code=201,body={'targetUserId':bob['id'],'role':'member'})
    req('POST','/api/v1/team-invitations/accept',b,body={'token':invite['token']})
    req('POST','/api/v1/team-invitations/accept',b,404,body={'token':invite['token']})
    root=req('POST','/api/v1/collections',code=201,body={'name':prefix})
    cp='/api/v1/collections/'+root['id']
    child=req('POST','/api/v1/collections',code=201,body={'name':'Nested','parentId':root['id']})
    notes=[]
    for fmt,content in [('plain_text',{'text':prefix}),('markdown',{'text':'# '+prefix}),('rich_text',{'type':'doc','content':[{'type':'paragraph','content':[{'type':'text','text':prefix}]}]})]:
        n=req('POST','/api/v1/notes',code=201,body={'title':prefix+' '+fmt,'contentFormat':fmt,'contentSchemaVersion':1,'content':content,'collectionId':child['id']});notes.append(n)
        assert req('GET','/api/v1/notes/'+n['id'])['content']==content
    np='/api/v1/notes/'+notes[0]['id']
    req('GET',np,b,404)
    share=req('POST',cp+'/shares',code=201,body={'recipients':[{'userId':bob['id'],'permissions':{'read':True,'edit':True,'readHistory':True}}]})
    sp='/api/v1/shares/'+share['id']
    assert req('GET',np,b)['version']==notes[0]['version']
    req('POST',np+'/shares',b,(403,404),body={'recipients':[{'userId':alice['id'],'sourceGrantId':share['recipients'][0]['grantId'],'permissions':{'read':True}}]})
    old=v(np);edit=req('PATCH',np,b,body={'expectedVersion':old,'title':prefix+' edited'})
    assert edit['version']==old+1
    req('PATCH',np,a,409,body={'expectedVersion':old,'title':'stale'})
    restored=req('POST',np+'/revisions/1/restore',b,body={'expectedVersion':edit['version']})
    assert restored['title']==notes[0]['title'] and restored['version']==edit['version']+1
    req('GET',np+'/revisions/compare',b,query={'fromVersion':1,'toVersion':restored['version']})
    result=req('GET','/api/v1/search',b,query={'q':prefix,'type':'note'})
    assert {n['id'] for n in notes} <= {n['id'] for n in result['items']}
    with tempfile.TemporaryDirectory() as temp:
        f=Path(temp)/'fixture.txt'; f.write_bytes(b'NOTE-13 attachment fixture\n')
        att=req('POST',np+'/attachments',b,201,query={'expectedVersion':v(np)},file=f)
        ap='/api/v1/attachments/'+att['id']
        assert req('GET',ap+'/content',b,binary=True)==f.read_bytes()
        import hashlib
        assert att['sha256']==hashlib.sha256(f.read_bytes()).hexdigest()
        req('PATCH',sp+'/recipients/'+bob['id'],body={'expectedVersion':v(sp),'permissions':{'read':True,'edit':False}})
        req('PATCH',np,b,403,body={'expectedVersion':v(np),'title':'denied'})
        req('DELETE',sp,code=204,query={'expectedVersion':v(sp)})
        req('GET',np,b,404);req('GET',ap+'/content',b,404)
        result=req('GET','/api/v1/search',b,query={'q':prefix,'type':'note'})
        assert not ({n['id'] for n in notes} & {n['id'] for n in result['items']})
        req('DELETE',ap,code=204,query={'expectedVersion':v(np)})
    # Remove only the resources this run created. Never purge a user-supplied ID.
    req('DELETE',cp,code=204,query={'expectedVersion':v(cp)})
    # Deletion bumps the resource version by one. Find the exact root in owner trash.
    page=req('GET','/api/v1/trash',query={'type':'collection','limit':100})
    matches=[x for x in page['items'] if x['id']==root['id']]
    if len(matches)!=1: raise RuntimeError('Fixture root not in first trash page; clean up manually')
    req('DELETE','/api/v1/trash/'+root['id'],code=204,query={'expectedVersion':matches[0]['version'],'confirm':'true'})
    req('DELETE',tp,code=204,body={'expectedVersion':v(tp)})
    print('PASS complete two-user cURL workflow')

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--disposable',action='store_true',required=True);p.parse_args()
    a=os.environ.get('NOTES_ACCESS_TOKEN_A');b=os.environ.get('NOTES_ACCESS_TOKEN_B')
    if not a or not b or a==b: p.exit(1,'Set NOTES_ACCESS_TOKEN_A and NOTES_ACCESS_TOKEN_B to different real access tokens.\n')
    try: workflow(os.environ.get('NOTES_BASE_URL','http://127.0.0.1:8080'),a,b)
    except (RuntimeError,ValueError,OSError,AssertionError) as e:p.exit(1,f'Workflow failed: {e}; disposable resources may remain.\n')
