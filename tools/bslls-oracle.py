"""Extract expected default-config diagnostics from BSL LS tests (test() method).

    tools/bslls-oracle.py BSL_LS_SOURCES OUT.json

BSL LS 1.0.7 (LGPL-3.0). Compare OUT.json with crates/bsl-check/tests/bslls-expected.json before copying it there:
the entries of these rules were completed by hand, their tests need metadata: DataExchangeLoading, DeprecatedMethodCall,
MissingCommonModuleMethod, PrivilegedModuleMethodCall, QueryToMissingMetadata, TransferringParametersBetweenClientAndServer,
Typo, UnsafeFindByCode.
"""
import re,json,sys,pathlib
root=pathlib.Path(sys.argv[1]); out={}
for f in sorted((root/'src/test/java/com/github/_1c_syntax/bsl/languageserver/diagnostics').glob('*DiagnosticTest.java')):
    key=f.name[:-len('DiagnosticTest.java')]
    s=f.read_text()
    bodies=[b for b in re.findall(r'@Test\s+void \w+\(\)\s*\{(.*?)\n  \}',s,re.S)
            if 'getDiagnostics()' in b and 'configure' not in b and 'context' not in b.lower()]
    if not bodies: continue
    # prefer test(), then the one with the most ranges
    named=re.search(r'void test\(\)\s*\{(.*?)\n  \}',s,re.S)
    body=named.group(1) if named and named.group(1) in bodies else max(bodies,key=lambda b:b.count('hasRange'))
    size=re.search(r'hasSize\((\d+)\)',body)
    ranges=[]
    for r in re.findall(r'hasRange\(\s*(\d+),\s*(\d+),\s*(\d+)(?:,\s*(\d+))?\s*\)',body):
        r=[int(x) for x in r if x!='']
        ranges.append(tuple(r) if len(r)==4 else (r[0],r[1],r[0],r[2]))
    # hasMessageOnRange("text", line, start, end) / ("text", l1, c1, l2, c2): the message is kept too
    msgs={}
    for txt,*r in re.findall(r'hasMessageOnRange\(\s*"((?:[^"\\]|\\.)*)"\s*,\s*(\d+),\s*(\d+),\s*(\d+)(?:,\s*(\d+))?\s*\)',body):
        r=[int(x) for x in r if x!='']
        t=tuple(r) if len(r)==4 else (r[0],r[1],r[0],r[2])
        ranges.append(t); msgs[str(list(t))]=txt.replace('\\"','"')
    # hasIssueOnRange(line, start, end, message, related) / (l1, c1, l2, c2, ...)
    for r in re.findall(r'hasIssueOnRange\(\s*(\d+),\s*(\d+),\s*(\d+)(?:,\s*(\d+))?\s*,',body):
        r=[int(x) for x in r if x!='']
        ranges.append(tuple(r) if len(r)==4 else (r[0],r[1],r[0],r[2]))
    if 'checkDiagnosticContent' in body:
        # related information ranges are listed too: only the diagnostic's own range counts
        ranges+= [tuple(map(int,r)) for r in re.findall(r'checkDiagnosticContent\(\s*[^,]+,\s*Ranges\.create\(\s*(\d+),\s*(\d+),\s*(\d+),\s*(\d+)\s*\)',body)]
    else:
        ranges+= [tuple(map(int,r)) for r in re.findall(r'Ranges\.create\(\s*(\d+),\s*(\d+),\s*(\d+),\s*(\d+)\s*\)',body)]
    empty='isEmpty()' in body and not ranges
    fx=root/'src/test/resources/diagnostics'/(key+'Diagnostic.bsl')
    out[key]={'size':int(size.group(1)) if size else (0 if empty else None),'ranges':ranges,'fixture':fx.exists(),**({'messages':msgs} if msgs else {})}
# Tests that mock the module type (getDiagnostics(dc)): taken by hand from their test() method.
out['UnusedLocalMethod']={'size':3,'ranges':[(1,10,1,24),(66,10,66,28),(70,10,70,41)],'fixture':True}
out['CodeOutOfRegion']={'size':7,'ranges':[(4,0,4,8),(8,0,9,9),(17,10,17,13),(24,10,24,12),(46,0,46,13),(57,0,57,7),(59,0,69,9)],'fixture':True}
out['AllFunctionPathMustHaveReturn']={'size':5,'ranges':[(0,8,0,27),(25,8,25,19),(93,8,93,27),(102,8,102,30),(131,8,131,33)],'fixture':True}
out['FunctionReturnsSamePrimitive']={'size':5,'ranges':[(0,8,0,23),(25,8,25,14),(35,8,35,17),(62,8,62,22),(82,8,82,32)],'fixture':True}
out['CompilationDirectiveLost']={'size':1,'ranges':[(9,8,9,16)],'fixture':True}
out['CommentedCode']={'size':12,'ranges':[(0,0,6,81),(16,4,34,16),(36,4,42,156),(44,4,49,16),(59,4,65,78),(76,0,80,18),(82,0,82,23),(84,0,85,38),(117,0,118,24),(203,0,203,32),(244,0,264,152),(268,4,270,22)],'fixture':True}
out['ServerSideExportFormMethod']={'size':3,'ranges':[(0,10,0,22),(8,10,8,19),(12,10,12,31)],'fixture':True}
out['ThisObjectAssign']={'size':1,'ranges':[(1,4,1,14)],'fixture':True}
out['ServerCallsInFormEvents']={'size':5,'ranges':[(18,4,18,47),(25,4,25,27),(39,4,39,27),(41,4,41,33),(48,4,48,33)],'fixture':True}
json.dump(out,open(sys.argv[2],'w'),ensure_ascii=False,indent=0)
full=[k for k,v in out.items() if v['fixture'] and v['size'] is not None and len(v['ranges'])==v['size']]
print(len(out),'parsed;',len(full),'with complete ranges')
