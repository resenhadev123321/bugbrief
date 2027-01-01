const assert=require('node:assert/strict');
const {test}=require('node:test');
const ai=require('../crates/bugbrief-server/assets/ai-chat.js');
test('sends only the explicit question and language, without chat history or model overrides',()=>{
 assert.deepEqual(ai.buildRequest('  how to fix?  ','pt'),{question:'how to fix?',language:'pt'});
 assert.deepEqual(ai.buildRequest(' ','en'),{question:'',language:'en'});
});
test('handles authorization, private-question requirement, free quota and provider errors',()=>{
 assert.equal(ai.errorKey(401),'login');assert.equal(ai.errorKey(403),'forbidden');assert.equal(ai.errorKey(429),'quota');
 assert.equal(ai.errorKey(503,'unconfigured'),'unconfigured');
 assert.equal(ai.errorKey(400,'question_required'),'question_required');
 assert.equal(ai.errorKey(400),'invalid_input');assert.equal(ai.errorKey(502),'error');
});
test('button sends report-scoped request and refreshes the existing chat',async()=>{
 const nodes={
  'call-report-ai':{disabled:false,setAttribute(){},removeAttribute(){},addEventListener(type,fn){this.click=fn;}},
  'comment-body':{value:'Por que acontece?'}, 'report-ai-status':{textContent:''}
 };
 global.document={documentElement:{lang:'pt-BR'},getElementById:id=>nodes[id]};
 global.localStorage={getItem:()=> 'fake-session-token'};
 let called=0,refresh=0;
 global.fetch=async(url,options)=>{
  called++;
  assert.equal(url,'/api/reports/test-id/comments/ai?invite=invite%20code');
  assert.deepEqual(JSON.parse(options.body),{question:'Por que acontece?',language:'pt'});
  assert.equal(options.headers.Authorization,'Bearer fake-session-token');
  return {ok:true,status:201,json:async()=>({comment_id:'new-comment',model:'some/free:free'})};
 };
 try{
  ai.bind({reportId:'test-id',invite:'invite code',onPublished:()=>{refresh++;}});
  await nodes['call-report-ai'].click();
  assert.equal(called,1);assert.equal(refresh,1);assert.equal(nodes['comment-body'].value,'');assert.equal(nodes['call-report-ai'].disabled,false);
 }finally{delete global.document;delete global.localStorage;delete global.fetch;}
});
