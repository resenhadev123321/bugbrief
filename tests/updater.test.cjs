const {test}=require('node:test');
const assert=require('node:assert/strict');
const {compare,select}=require('../android/assets/ui/updater.js');
const base='https://github.com/resenhadev123321/bugbrief/releases/download/v0.2.0/';
const release={tag_name:'v0.2.0',draft:false,prerelease:false,assets:['windows_x64.exe','amd64.AppImage','android.apk'].map(suffix=>{
 const name='BugBrief_0.2.0_'+suffix;
 return {name,state:'uploaded',size:1024,browser_download_url:base+name};
})};
test('numeric versions and no downgrade',()=>{
 assert.equal(compare('v0.10.0','0.9.99'),1);
 assert.equal(compare('0.1.1','v0.1.1'),0);
 assert.equal(select(release,'1.0.0','windows').state,'current');
 assert.throws(()=>compare('0.3.0-beta','0.2.0'));
});
test('select only exact asset for installed platform',()=>{
 for(const [platform,suffix] of Object.entries({windows:'windows_x64.exe',linux:'amd64.AppImage',android:'android.apk'})){
  const value=select(release,'0.1.1',platform);
  assert.equal(value.state,'available');assert.equal(value.url,base+'BugBrief_0.2.0_'+suffix);
 }
 assert.equal(select({...release,assets:[]},'0.1.1','android').state,'missing');
});
test('reject malformed releases and untrusted assets',()=>{
 for(const r of [null,{...release,draft:true},{...release,prerelease:true},{...release,tag_name:'v0.2.0-rc.1'}]) assert.throws(()=>select(r,'0.1.1','windows'));
 for(const changes of [{browser_download_url:'https://attacker.invalid/a.exe'},{size:0},{state:'new'}]){
  assert.equal(select({...release,assets:[{...release.assets[0],...changes}]},'0.1.1','windows').state,'missing');
 }
 assert.equal(select({...release,assets:[release.assets[0],release.assets[0]]},'0.1.1','windows').state,'missing');
});
