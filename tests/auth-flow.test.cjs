const assert = require('node:assert/strict');
const {test}=require('node:test');
const auth=require('../crates/bugbrief-server/assets/auth-flow.js');
test('only a real session is accepted', async()=>{
  assert.equal(auth.session({token:undefined,email:'test@example.invalid'}),false);
  assert.equal(auth.session({challenge:'a'.repeat(64),method:'email'}),false);
  const session={token:'a'.repeat(64),email:'test@example.invalid',user_id:'test'};
  assert.equal(await auth.complete({ok:true},session),session);
});
test('malformed or denied challenge is rejected without storing a token',async()=>{
  global.feedback={t:()=> 'Failure'};
  await assert.rejects(()=>auth.complete({ok:true},{verification_required:true,method:'email',challenge:'123456'}));
  await assert.rejects(()=>auth.complete({ok:false},{error:'Denied'}),/Denied/);
});
test('email delivery warning is translated and omitted for authenticator codes',()=>{
  const previous=global.document;
  try {
    global.document={documentElement:{lang:'pt-BR'}};
    assert.match(auth.deliveryNotice('email'),/até 5 minutos/);
    assert.match(auth.deliveryNotice('email'),/spam/);
    assert.equal(auth.deliveryNotice('totp'),null);
    for(const lang of ['en','es','fr','de','it','ja']){
      global.document.documentElement.lang=lang;
      assert.match(auth.deliveryNotice('email'),/5/);
      assert.notEqual(auth.deliveryNotice('email'),'emailDelay');
    }
  } finally {global.document=previous;}
});
test('retired login MFA challenges are rejected, even if structurally valid',async()=>{
  global.feedback={t:()=> 'Failure'};
  for(const method of ['email','totp']) {
    await assert.rejects(()=>auth.complete({ok:true},{two_factor_required:true,method,challenge:'a'.repeat(64)}),/Failure/);
  }
  assert.equal(auth.manage,undefined);
});
