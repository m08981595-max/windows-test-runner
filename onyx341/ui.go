package main

const uiHTML = `<!DOCTYPE html>
<html lang="ar" dir="rtl"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>ONYX</title>
<style>
*{box-sizing:border-box;font-family:"Segoe UI",Tahoma,Arial,sans-serif}
body{margin:0;background:#141012;color:#F3ECEE;padding:14px}
.wrap{max-width:1440px;margin:0 auto;display:grid;grid-template-columns:minmax(0,1fr) 204px;grid-template-areas:"head head" "main nav" "foot nav";direction:ltr;gap:14px;align-items:start}
.head{grid-area:head}.nav{grid-area:nav}.sec{grid-area:main;min-width:0}.foot{grid-area:foot}
@media(max-width:820px){.wrap{grid-template-columns:1fr;grid-template-areas:"head" "nav" "main" "foot"}}
.head,.nav,.sec,.foot{direction:rtl}
.head{display:flex;align-items:center;justify-content:space-between;background:#1F171A;border:1px solid #3A2A30;border-radius:16px;padding:12px 18px}
.logo{display:flex;align-items:center;gap:12px}
.mark{width:46px;height:46px;border-radius:13px;background:linear-gradient(160deg,#8E2440,#5E1628);display:flex;align-items:center;justify-content:center;font-size:25px;color:#fff;box-shadow:0 6px 18px rgba(142,36,64,.5)}
h1{margin:0;font-size:24px}.sub{color:#B9A8AD;font-size:11px;letter-spacing:2px}
.dot{color:#4CAF82;font-size:14px;font-weight:700}
.panel{background:#1F171A;border:1px solid #3A2A30;border-radius:16px;padding:14px 16px}
.label{color:#B9A8AD;font-size:12px;letter-spacing:1.2px;font-weight:700;margin-bottom:10px}
.note{color:#B9A8AD;font-size:13px;line-height:1.75}
.note b{color:#E4D6DA}
.stats{display:grid;grid-template-columns:repeat(6,1fr);gap:10px}
@media(max-width:1150px){.stats{grid-template-columns:repeat(3,1fr)}}
@media(max-width:620px){.stats{grid-template-columns:repeat(2,1fr)}}
.stat{background:#1F171A;border:1px solid #3A2A30;border-radius:14px;padding:10px 14px;display:flex;flex-direction:column;justify-content:center;gap:2px;min-height:66px}
.statk{color:#B9A8AD;font-size:11px;letter-spacing:1px;font-weight:700}
.statv{font-size:16px;font-weight:800;line-height:1.35;overflow-wrap:anywhere}
.statv.good{color:#4CAF82}.statv.dim{color:#B9A8AD;font-size:15px}
.statv.ltr{direction:ltr;text-align:right}
.modes{display:grid;grid-template-columns:repeat(4,1fr);gap:14px;align-items:stretch}
@media(max-width:1150px){.modes{grid-template-columns:repeat(2,1fr)}}
@media(max-width:620px){.modes{grid-template-columns:1fr}}
.modecard{display:flex;flex-direction:column}
.modecard.devil{border-color:#7c2d12;background:linear-gradient(180deg,#1a120b,#1F171A)}
.modetitle{font-size:19px;font-weight:800;margin-bottom:6px}
.modedesc{color:#CBB8BE;font-size:13px;line-height:1.75;flex:1}
.modecard .row{margin-top:auto;padding-top:12px}
.chips{display:flex;gap:6px;flex-wrap:wrap;margin-top:10px}
.chips span{border:1px solid #453239;border-radius:999px;padding:3px 10px;font-size:12px;color:#CBB8BE}
.dnsrow{display:grid;grid-template-columns:repeat(4,1fr);gap:10px}
@media(max-width:640px){.dnsrow{grid-template-columns:repeat(2,1fr)}}
.modebar{display:flex;flex-wrap:wrap;gap:6px 22px;align-items:center;justify-content:space-between;padding:10px 16px}
#stProt{font-size:14px;line-height:1.55}
.modebar .note{font-size:13px}
.cols{display:grid;grid-template-columns:1fr 1fr;gap:14px;align-items:stretch}
@media(max-width:920px){.cols{grid-template-columns:1fr}}
.col{display:flex;flex-direction:column;gap:14px;min-width:0}
.col>.fill{flex:1;display:flex;flex-direction:column}
.col>.fill .bottom{margin-top:auto;padding-top:10px}
.iprow{display:flex;justify-content:space-between;align-items:center;gap:10px;flex-wrap:wrap}
#ip{font-size:30px;font-weight:800;direction:ltr}
.wan{border:1px solid #453239;border-radius:8px;padding:6px 10px;color:#CBB8BE;font-size:13px;direction:ltr}
.steps{display:grid;grid-template-columns:repeat(4,1fr);gap:10px;margin-top:12px}
@media(max-width:560px){.steps{grid-template-columns:repeat(2,1fr)}}
.step{background:#171114;border:1px solid #3A2A30;border-radius:12px;padding:10px 8px;text-align:center;font-size:14px;color:#E4D6DA}
.step .ic{display:inline-flex;width:24px;height:24px;border-radius:50%;align-items:center;justify-content:center;background:#453239;color:#B9A8AD;margin-inline-end:6px;font-size:13px}
.step.run{border-color:#A62E4D}.step.run .ic{background:#A62E4D;color:#fff;animation:pulse 1s infinite}
.step.ok .ic{background:#3E9B6E;color:#fff}.step.fail{border-color:#A62E4D;color:#FFB4A2}.step.fail .ic{background:#A62E4D;color:#fff}
@keyframes pulse{50%{opacity:.45}}
.fields{display:grid;grid-template-columns:1fr 1fr 1fr;gap:12px}
@media(max-width:640px){.fields{grid-template-columns:1fr}}
label{font-size:13px;color:#CBB8BE;display:block;margin-bottom:6px}
input,select{width:100%;background:#171114;border:1px solid #453239;color:#fff;border-radius:10px;padding:11px;font-size:15px;direction:ltr;text-align:left}
select{direction:rtl;text-align:right}
input:focus,select:focus{outline:none;border-color:#A62E4D;box-shadow:0 0 0 3px rgba(166,46,77,.3)}
.row{display:flex;gap:10px;margin-top:12px;flex-wrap:wrap}
.row:first-of-type{margin-top:0}
button{border:0;border-radius:12px;padding:13px 16px;font-size:15px;font-weight:700;cursor:pointer;transition:transform .08s,filter .15s,box-shadow .15s;user-select:none}
button:hover{filter:brightness(1.15)}
button:active,.pressed{transform:scale(.96);filter:brightness(1.35);box-shadow:inset 0 3px 10px rgba(0,0,0,.55)}
button:disabled{opacity:.5;cursor:wait;transform:none}
#go{flex:1;background:linear-gradient(160deg,#8E2440,#6E1B30);color:#fff;font-size:18px;box-shadow:0 8px 22px rgba(142,36,64,.4)}
.ghost{background:#171114;color:#F3ECEE;border:1px solid #453239}
#devilOn{flex:1;background:linear-gradient(160deg,#9a3412,#7c2d12);color:#fff}
#result{margin-top:10px;font-size:16px;font-weight:700;min-height:22px}
#log{background:#100B0D;border:1px solid #3A2A30;border-radius:12px;padding:12px;height:190px;overflow:auto;font-size:13px;line-height:1.9;color:#D8C6CB;white-space:pre-wrap;direction:rtl}
.opts{display:flex;gap:16px;align-items:center;margin-top:12px;color:#CBB8BE;font-size:14px;flex-wrap:wrap}
.opts select{width:auto;padding:7px 10px;font-size:14px}
.two{display:grid;grid-template-columns:1fr 1fr;gap:10px}
@media(max-width:640px){.two{grid-template-columns:1fr}}
.foldgrid{display:grid;grid-template-columns:1fr 1fr;gap:14px;align-items:start}
@media(max-width:920px){.foldgrid{grid-template-columns:1fr}}
details.panel{padding:0;overflow:hidden}
details.panel>summary{cursor:pointer;list-style:none;padding:14px 16px;font-size:16px;font-weight:800;display:flex;align-items:center;gap:8px}
details.panel>summary::-webkit-details-marker{display:none}
details.panel>summary::before{content:"▸";color:#A62E4D;font-size:18px;transition:transform .15s}
details.panel[open]>summary::before{transform:rotate(90deg)}
details.panel>summary .hint{margin-inline-start:auto;color:#9A858C;font-size:12px;font-weight:400}
.foldbody{padding:0 16px 16px}
.foldbody .note{margin-top:10px}
.foot{display:flex;justify-content:space-between;color:#9A858C;font-size:12px}
.foot button{background:none;color:#9A858C;font-size:12px;padding:0;font-weight:400}

.nav{display:flex;flex-direction:column;gap:8px;position:sticky;top:14px}
@media(max-width:820px){.nav{flex-direction:row;flex-wrap:wrap;position:static}.nav button{flex:1 1 30%}}
.nav button{background:#1F171A;border:1px solid #3A2A30;color:#CBB8BE;padding:12px 14px;font-size:15px;display:flex;align-items:center;gap:10px;text-align:right}
.nav button.active{background:linear-gradient(160deg,#8E2440,#5E1628);color:#fff;border-color:#8E2440}
.sec{display:none;flex-direction:column;gap:14px}
.sec.on{display:flex}
.homecards{display:grid;grid-template-columns:repeat(4,1fr);gap:14px;align-items:stretch}
@media(max-width:1150px){.homecards{grid-template-columns:repeat(2,1fr)}}
@media(max-width:620px){.homecards{grid-template-columns:1fr}}
.homecard{cursor:pointer;display:flex;flex-direction:column;gap:6px;height:100%}
.homecards{grid-auto-rows:1fr}.stats{grid-auto-rows:1fr}.modes{grid-auto-rows:1fr}
.icn{width:20px;height:20px;flex:none;stroke:currentColor;fill:none;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}
.homecard .t{display:flex;align-items:center;gap:9px}.homecard .icn{width:24px;height:24px;color:#E08AA5;stroke:#E08AA5}
.tabs{display:flex;gap:8px;flex-wrap:wrap}.tabs button{background:#1F171A;border:1px solid #3A2A30;color:#CBB8BE;padding:10px 18px}.tabs button.active{background:#8E2440;color:#fff;border-color:#8E2440}
.num{direction:ltr;unicode-bidi:isolate;display:inline-block}
.homecard:hover{border-color:#A62E4D}
.homecard .t{font-size:18px;font-weight:800}
.homecard .s{color:#CBB8BE;font-size:13px;line-height:1.7;flex:1}
.quick{display:grid;grid-template-columns:repeat(4,1fr);gap:10px}
@media(max-width:920px){.quick{grid-template-columns:repeat(2,1fr)}}
.bar{height:10px;background:#171114;border-radius:99px;overflow:hidden;margin-top:6px}
.bar i{display:block;height:100%;background:linear-gradient(90deg,#4CAF82,#E0A63A,#8E2440)}
.listrow{display:flex;justify-content:space-between;align-items:center;gap:10px;padding:9px 0;border-bottom:1px solid #3A2A30;font-size:14px}
.listrow:last-child{border-bottom:0}
.listrow button{padding:7px 12px;font-size:13px}
#homeLog{background:#100B0D;border:1px solid #3A2A30;border-radius:12px;padding:10px 12px;height:110px;overflow:auto;font-size:13px;line-height:1.9;color:#D8C6CB;white-space:pre-wrap}
.bigtime{font-size:44px;font-weight:800;text-align:center;direction:ltr}
#toast{position:fixed;bottom:22px;inset-inline-start:50%;transform:translateX(50%) translateY(80px);background:#8E2440;color:#fff;padding:12px 22px;border-radius:12px;font-weight:700;font-size:15px;opacity:0;transition:.25s;z-index:9;box-shadow:0 10px 30px rgba(0,0,0,.5)}
#toast.show{opacity:1;transform:translateX(50%) translateY(0)}
</style></head><body>
<div class="wrap">
 <div class="head">
 <div class="logo"><div class="mark"><svg class="icn" viewBox="0 0 24 24" aria-hidden="true"><path d="M13 2L4 14h6l-1 8 9-12h-6z"/></svg></div><div><h1>ONYX</h1><div class="sub">شبكة · حماية · جهاز · مذاكرة</div></div></div>
 <div class="dot" id="ready">● جاهز</div>
 </div>

 <div class="nav" id="nav">
 <button data-sec="home" class="active"><svg class="icn" viewBox="0 0 24 24" aria-hidden="true"><path d="M3 11l9-8 9 8"/><path d="M5 10v10h14V10"/></svg>الرئيسية</button>
 <button data-sec="network"><svg class="icn" viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c3 3.5 3 14.5 0 18M12 3c-3 3.5-3 14.5 0 18"/></svg>الشبكة</button>
 <button data-sec="protection"><svg class="icn" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z"/><path d="M9 12l2 2 4-4"/></svg>الحماية</button>
 <button data-sec="device"><svg class="icn" viewBox="0 0 24 24" aria-hidden="true"><rect x="3" y="5" width="18" height="12" rx="2"/><path d="M9 21h6M12 17v4"/></svg>الجهاز</button>
 <button data-sec="cleanup"><svg class="icn" viewBox="0 0 24 24" aria-hidden="true"><path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v6M14 11v6"/></svg>التنضيف</button>
 <button data-sec="startup"><svg class="icn" viewBox="0 0 24 24" aria-hidden="true"><path d="M5 15c-1.5 1.2-2 5-2 5s3.8-.5 5-2"/><path d="M12 15c5-3 7-8 7-12-4 0-9 2-12 7l-2 5 5-2z"/><circle cx="14" cy="9" r="2"/></svg>بدء التشغيل</button>
 <button data-sec="apps"><svg class="icn" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3l8 4.5v9L12 21l-8-4.5v-9z"/><path d="M4 7.5l8 4.5 8-4.5M12 12v9"/></svg>البرامج</button>
 <button data-sec="study"><svg class="icn" viewBox="0 0 24 24" aria-hidden="true"><path d="M4 5a2 2 0 012-2h13v16H6a2 2 0 00-2 2z"/><path d="M4 19a2 2 0 012-2h15"/></svg>المذاكرة</button>
 <button data-sec="tools"><svg class="icn" viewBox="0 0 24 24" aria-hidden="true"><path d="M14 7a4 4 0 015.6-3.7L16 7l2 2 3.7-3.6A4 4 0 0118 11l-9.5 9.5a2.1 2.1 0 01-3-3z"/></svg>الأدوات</button>
 </div>
 <section class="sec on" id="sec-home">
 <div class="stats">
  <div class="stat"><div class="statk">وضع الشبكة</div><div class="statv" id="hMode">—</div></div>
  <div class="stat"><div class="statk">الـIP / البلد</div><div class="statv ltr" id="hIp">—</div></div>
  <div class="stat"><div class="statk">البينج</div><div class="statv dim" id="hPing">—</div></div>
  <div class="stat"><div class="statk">المعالج / الرام</div><div class="statv dim" id="hCpu">— قيس من قسم الجهاز</div></div>
  <div class="stat"><div class="statk">الحماية</div><div class="statv dim" id="hProt">—</div></div>
  <div class="stat"><div class="statk">البطارية / القرص</div><div class="statv dim" id="hBat">—</div></div>
 </div>
 <div class="panel"><div class="label"> إجراءات سريعة</div>
  <div class="quick">
  <button id="qSpeed" style="background:linear-gradient(160deg,#8E2440,#5E1628);color:#fff"> وضع السرعة</button>
  <button id="qPrivacy" style="background:linear-gradient(160deg,#8E2440,#5E1628);color:#fff"> وضع الخصوصية</button>
  <button class="ghost" id="qCleanup"> فحص تنضيف</button>
  <button class="ghost" id="qStudy"> وضع المذاكرة</button>
  </div>
 </div>
 <div class="homecards" id="homeCards"></div>
 <div class="panel"><div class="label"> آخر السجل</div><div id="homeLog"></div></div>
 </section>
 <section class="sec" id="sec-network">
 <div class="tabs" id="netTabs"><button data-tab="modes" class="active">الأوضاع</button><button data-tab="router">الراوتر وTor</button><button data-tab="measure">القياس والإعلانات</button><button data-tab="log">السجل والشرح</button></div>
 <div class="stats">
 <div class="stat"><div class="statk">الوضع الحالي</div><div class="statv" id="stMode">—</div></div>
 <div class="stat"><div class="statk">الـIP اللي المواقع شايفاه</div><div class="statv ltr" id="stIp">—</div></div>
 <div class="stat"><div class="statk">البلد</div><div class="statv dim" id="stCountry">لسه ما اتفحصتش</div></div>
 <div class="stat"><div class="statk">البينج (آخر قياس)</div><div class="statv dim" id="stPing">— قيس من تحت</div></div>
 <div class="stat"><div class="statk">سرعة التنزيل (آخر عينة)</div><div class="statv dim" id="stSpeed">— قيس من تحت</div></div>
 <div class="stat"><div class="statk">منع الإعلانات والحماية</div><div class="statv dim" id="stProt">—</div></div>
 </div>
 <div class="modes">
 <div class="panel modecard">
  <div class="modetitle"> وضع السرعة</div>
  <div class="modedesc">Tor مقفول، البروكسي متشال، QUIC مسموح، أسرع DNS مقاس فعليًا، وWARP لو متثبت. ده أسرع وضع لليوتيوب واللعب والتنزيل.<br><b>المقايضة بصراحة:</b> المواقع بتشوف IP بتاعك الحقيقي (أو بتاع WARP).</div>
  <div class="chips"><span>▶ يوتيوب</span><span> لعب</span><span>⬇ تنزيل</span><span>أقل بينج</span></div>
  <div class="row"><button id="speedMode" style="flex:1;background:linear-gradient(160deg,#8E2440,#5E1628);color:#fff"> فعّل وضع السرعة</button></div>
 </div>
 <div class="panel modecard">
  <div class="modetitle"> وضع الخصوصية</div>
  <div class="modedesc">كل حاجة من Tor (3 ريليهات) وQUIC مقفول عشان ما يهربش براه، فبلدك بتتغير فعلًا. بلد Tor بتتختار من كارت Tor تحت.<br><b>بصراحة:</b> Tor بطيء وبينجه عالي بطبيعته، ويوتيوب عليه ممكن يبقى صوت بس.</div>
  <div class="chips"><span> بلد مختلفة</span><span> تخفي</span><span>QUIC مقفول</span></div>
  <div class="row"><button id="privacyMode" style="flex:1;background:linear-gradient(160deg,#8E2440,#5E1628);color:#fff"> فعّل الخصوصية (Tor)</button></div>
 </div>
 <div class="panel modecard devil">
  <div class="modetitle"> وضع العفريت</div>
  <div class="modedesc">IP جديد من الراوتر + Tor ببلدك + DNS حجب إعلانات، لمدة انت تحددها وبعدها كل حاجة ترجع زي ما كانت. النجاح بيتقال بس بعد تحقق فعلي من بلد الخروج.</div>
  <div class="chips"><span>IP جديد</span><span> Tor</span><span> حجب إعلانات</span><span>⏱ يرجع لوحده</span></div>
  <div class="two" style="margin-top:12px">
  <div><label>بلد العفريت</label><select id="devilCountry"></select></div>
  <div><label>المدة</label><select id="devilMin"><option value="15">مؤقت 15 دقيقة</option><option value="30" selected>مؤقت 30 دقيقة</option><option value="60">مؤقت ساعة</option><option value="120">مؤقت ساعتين</option><option value="0">دائم لحد ما أوقّفه</option><option value="-1">⏱ وقت أنا أحدده…</option></select></div>
  </div>
  <input id="devilCustom" type="number" min="1" placeholder="اكتب أي عدد دقائق" style="margin-top:10px;display:none">
  <div class="row">
  <button id="devilOn"> فعّله</button>
  <button class="ghost" id="devilOff">وقّفه ورجّع كل حاجة</button>
  </div>
 </div>
 <div class="panel modecard">
  <div class="modetitle"> وضع بلد الحساب</div>
  <div class="modedesc">إشارات البلد كلها مرة واحدة على <b>بروفايل Chrome الأساسي بتاعك</b> (نفس حساباتك وتبويباتك، من غير بروفايل جديد): Tor بالبلد + لغة وتوقيت مطابقين + حارس WebRTC + حجب الموقع الجغرافي.<br><b>بصراحة:</b> مش بيغيّر بلد حساب جوجل المسجلة.</div>
  <div style="margin-top:12px"><label>بلد الحساب</label><select id="accountCountry"></select></div>
  <div class="row">
  <button id="accountOn" style="flex:1;background:linear-gradient(160deg,#8E2440,#5E1628);color:#fff"> فعّله</button>
  <button class="ghost" id="accountOff">وقّفه ورجّع كل حاجة</button>
  </div>
  <div id="accountChecks" class="note" style="margin-top:8px"></div>
 </div>
 </div>
 <div class="panel modebar">
 <div id="modeStatus" class="note"></div>
 <div id="modeChecks" class="note"></div>
 </div>
 <div class="cols">
 <div class="col">
  <div class="panel">
  <div class="label">PUBLIC IP — العنوان اللي المواقع شايفاك بيه</div>
  <div class="iprow"><div id="ip">—</div><div class="wan" id="wan">WAN</div></div>
  <div class="steps" id="steps"></div>
  <div id="result"></div>
  </div>
  <div class="panel">
  <div class="label">بيانات الراوتر — تغيير الـIP من الراوتر نفسه</div>
  <div class="fields">
   <div><label>عنوان الراوتر</label><input id="router" value="192.168.1.1"></div>
   <div><label>اسم المستخدم</label><input id="user" value="vodafone"></div>
   <div><label>باسورد الراوتر</label><input id="pass" type="password" placeholder="اللي على ضهر الراوتر"></div>
  </div>
  <div class="opts">
   <span>انتظار بعد الفصل <select id="wait"><option value="8">8 ثواني</option><option value="15">15 ثانية</option><option value="30">30 ثانية</option></select></span>
   <label style="margin:0"><input type="checkbox" id="save" checked style="width:auto"> احفظ البيانات على الجهاز ده (مشفرة)</label>
  </div>
  <div class="row">
   <button id="go"> دلوقتي غيّر الـIP</button>
   <button class="ghost" id="check">فحص IP</button>
  </div>
  <div class="row">
   <button class="ghost" id="reconnect" style="flex:1">استعادة الاتصال</button>
   <button class="ghost" id="diag" style="flex:1">تشخيص الراوتر</button>
   <button class="ghost" id="copyLog" style="flex:1">نسخ اللوج</button>
  </div>
  </div>
  <div class="panel">
  <div class="label"> تغيير البلد لوحدها — Tor / WARP</div>
  <div class="two">
   <div><label>بلد Tor</label><select id="country"></select></div>
   <div><label>&nbsp;</label><div class="row" style="margin:0"><button class="ghost" id="torOn" style="flex:1">شغّل Tor</button><button class="ghost" id="torOff" style="flex:1">وقّف Tor</button></div></div>
  </div>
  <div class="note" style="margin-top:8px">Tor بيغيّر بلدك فعلًا بس أبطأ، أول مرة بينزّل 23 ميجا. WARP سريع وبيبدّل الـIP بس البلد غالبًا زي ما هي.</div>
  <div class="row">
   <button class="ghost" id="warpOn" style="flex:1">وصّل WARP</button>
   <button class="ghost" id="warpOff" style="flex:1">اقطع WARP</button>
   <button class="ghost" id="warpDl" style="flex:1">تنزيل WARP</button>
  </div>
  <div class="row">
   <button class="ghost" id="warpFix" style="flex:1"> شغّل خدمة WARP (لو الخدمة مقفولة/معطّلة — UAC مرة)</button>
  </div>
  <div id="warpStatus" class="note" style="margin-top:8px"></div>
  </div>
  <div class="panel">
  <div class="label">▶ البث والهوية — تجاوز يوتيوب + هوية جديدة</div>
  <label style="margin:0;display:block;line-height:1.75"><input type="checkbox" id="bypassToggle" style="width:auto"> تجاوز بث يوتيوب في وضع الخصوصية: يوتيوب يطلع مباشر بسرعة خطك وباقي المواقع من Tor — <b>بس يوتيوب هيشوف IP بتاعك الحقيقي</b>. مقفول افتراضيًا، وما بيشتغلش أبدًا في وضع العفريت أو بلد الحساب</label>
  <div class="row">
   <button class="ghost" id="newIdentity" style="flex:1"> هوية جديدة (دوائر Tor جديدة)</button>
   <button class="ghost" id="ytTest" style="flex:1">▶ اختبار يوتيوب في Chrome</button>
  </div>
  <div id="ytOut" class="note" style="margin-top:8px"></div>
  </div>
  <div class="panel fill">
  <div class="label"> صيّاد IP سريع + تغيير تلقائي</div>
  <div class="row" style="margin:0">
   <button class="ghost" id="hunt" style="flex:1">اصطاد IP ببينج قليل (لحد 5 محاولات)</button>
   <select id="auto" style="width:auto"><option value="0">تلقائي: مقفول</option><option value="15">كل 15 دقيقة</option><option value="30">كل 30 دقيقة</option><option value="60">كل ساعة</option></select>
  </div>
  <div id="history" class="note bottom"></div>
  </div>
 </div>
 <div class="col">
  <div class="panel">
  <div class="label"> القياس — بينج وDNS وسحب الخلفية، مقاس فعليًا</div>
  <div class="row" style="margin:0">
   <button class="ghost" id="metricsBtn" style="flex:1"> قيس دلوقتي: بينج + DNS + سحب الخلفية</button>
   <button class="ghost" id="metricsDl" style="flex:1">قيس + عينة سرعة تنزيل</button>
  </div>
  <div class="row">
   <button class="ghost" id="dnsFastest" style="flex:1"> طبّق أسرع DNS مقاس</button>
   <button class="ghost" id="dnsRestore" style="flex:1">رجّع DNS الأصلي</button>
   <button class="ghost" id="dnsFlush" style="flex:1">امسح كاش DNS</button>
  </div>
  <div id="metricsOut" class="note" style="margin-top:8px"></div>
  </div>
  <div class="panel">
  <div class="label"> منع الإعلانات — يوتيوب والمواقع</div>
  <div class="note">طبقتين: <b>DNS AdGuard</b> بيحجب إعلانات مواقع كتير، و<b>مانع جوه المتصفح</b> (uBlock Origin Lite) هو اللي بيوقف إعلانات يوتيوب. التفعيل بيحفظ DNS القديم وبيرجّعه بالظبط عند الإيقاف.</div>
  <div class="row">
   <button id="adblockOn" style="flex:1;background:linear-gradient(160deg,#8E2440,#5E1628);color:#fff"> فعّل منع الإعلانات</button>
   <button class="ghost" id="adblockOff" style="flex:1">وقّفه ورجّع DNS</button>
  </div>
  <div id="adblockStatus" class="note" style="margin-top:8px"></div>
  <div class="row">
   <button class="ghost" id="storeChrome" style="flex:1">متجر Chrome الرسمي</button>
   <button class="ghost" id="storeEdge" style="flex:1">متجر Edge الرسمي</button>
   <button class="ghost" id="storeFirefox" style="flex:1">uBlock Origin لفايرفوكس</button>
  </div>
  <div class="note" style="margin-top:8px">بعد التفعيل اقفل المتصفح وافتحه تاني عشان الإضافة تظهر. تغيير DNS ممكن يطلب موافقة مسؤول (UAC) مرة واحدة.</div>
  </div>
  <div class="panel">
  <div class="label"> DNS جاهز (للكمبيوتر، محتاج مسؤول) + فحص الهوية</div>
  <div class="dnsrow">
   <button class="ghost dns" data-p="cloudflare">Cloudflare 1.1.1.1</button>
   <button class="ghost dns" data-p="adguard">AdGuard — حجب إعلانات</button>
   <button class="ghost dns" data-p="google">Google 8.8.8.8</button>
   <button class="ghost dns" data-p="auto">رجّع التلقائي</button>
  </div>
  <div class="row">
   <button class="ghost" id="checkAll" style="flex:1"> افحص الهوية: IP + بلد + مدينة + شركة + IPv6 + بينج</button>
  </div>
  <div id="checkOut" class="note" style="margin-top:8px"></div>
  </div>
  <div class="panel fill">
  <div class="label"> الحماية — ملخص سريع</div>
  <div id="protSummary" class="note"></div>
  <div id="ksStatus" class="note" style="margin-top:6px"></div>
  <div class="row">
   <button class="ghost" id="scanBtn" style="flex:1"> افحص أمان الجهاز</button>
   <button class="ghost" id="leakBtn" style="flex:1"> فحص التسريب</button>
  </div>
  <div id="scanOut" class="note" style="margin-top:8px"></div>
  <div id="leakOut" class="note" style="margin-top:8px"></div>
  <div class="row bottom" style="margin-top:auto">
   <button class="ghost" id="ksRestore" style="flex:1"> استرجاع طارئ للفايروول</button>
  </div>
  <div class="note" style="margin-top:8px">Defender وقائمة الدومينات الخبيثة والـKill switch بالتفصيل في قسم «الحماية الكاملة» المطوي تحت.</div>
  </div>
 </div>
 </div>
 <div class="foldgrid">
 <details class="panel">
  <summary> الحماية الكاملة — Defender والتسريب والفايروول<span class="hint">دوس للفتح</span></summary>
  <div class="foldbody">
  <div class="note" style="margin-top:0">مفيش محرك فيروسات وهمي هنا: بنشغّل <b>Windows Defender الحقيقي</b> اللي على جهازك ونقرا حالته ونشغّل فحوصاته، وجنبه فحص استكشافي بيدوّر على علامات مشبوهة وبيقول إنه استكشافي.</div>
  <div class="row">
   <button class="ghost" id="defStatus" style="flex:1">حالة Defender</button>
   <button class="ghost" id="defQuick" style="flex:1">فحص سريع بـDefender</button>
  </div>
  <div class="row">
   <input id="defPath" placeholder="مسار مجلد/ملف لفحص مخصص" style="flex:2">
   <button class="ghost" id="defCustom" style="flex:1">افحص المسار ده</button>
  </div>
  <div id="defOut" class="note" style="margin-top:8px"></div>
  <div class="row">
   <button class="ghost" id="heurBtn" style="flex:1"> فحص استكشافي: تنزيلات + بدء تشغيل</button>
  </div>
  <div id="heurOut" class="note" style="margin-top:8px"></div>
  <label style="margin-top:12px;display:block;line-height:1.75"><input type="checkbox" id="blocklistToggle" style="width:auto"> قائمة دومينات خبيثة (مرآة URLhaus المجانية) في ملف hosts على مستوى الجهاز <span id="blocklistCount"></span> — حدودها: دومينات مطابقة بالظبط، ومتصفح بـDNS مشفر (DoH) ممكن يتجاوزها، وبتحتاج موافقة مسؤول مرة</label>
  <label style="margin-top:12px;display:block;line-height:1.75"><input type="checkbox" id="ksToggle" style="width:auto"> Kill switch مع Tor: الفايروول يحظر أي خروج بره Tor والشبكة المحلية والراوتر 192.168.1.1 وTailscale طول ما Tor شغال — <b>Direct السحابي على 443 هيتوقف أثناءه</b> (السماح بـ443 كان هيخلي المتصفح يهرب بره Tor)، ومسار Tailscale/المحلي مفتوح، والفايروول بيرجع لطبيعته لوحده لما Tor يقف أو الأداة تفتح من جديد</label>
  </div>
 </details>
 <details class="panel">
  <summary> السجل<span class="hint">دوس للفتح</span></summary>
  <div class="foldbody">
  <div id="log"></div>
  <div class="note">بيفصل اتصال الإنترنت من الراوتر نفسه ويرجّعه، فالشركة تديلك IP جديد — من غير ريستارت ومن غير ما الواي فاي يقع. الباسورد مبيطلعش بره جهازك.</div>
  </div>
 </details>
 </div>
 <details class="panel">
 <summary> الشرح الصريح — حدود كل وضع قبل ما تفعّله<span class="hint">دوس للفتح</span></summary>
 <div class="foldbody">
  <div class="note" style="margin-top:0"><b>السرعة والخصوصية:</b> Tor بطيء وبينجه عالي بطبيعته (3 ريليهات وQUIC مقفول عشان ما يهربش براه) — مفيش تظبيط بيخليه سريع، ويوتيوب عليه ممكن يبقى صوت بس. السرعة الحقيقية في وضع السرعة: Tor مقفول، بروكسي متشال، QUIC مسموح، أسرع DNS مقاس فعليًا، وWARP لو متثبت. المقايضة: المواقع بتشوف IP بتاعك الحقيقي (أو بتاع WARP).</div>
  <div class="note"><b>وضع العفريت:</b> IP جديد من الراوتر + Tor ببلدك المختارة + DNS حجب إعلانات. WARP بيقف مؤقتًا أثناء Tor عشان خروجه ما يغطيش بلد Tor في المتصفح، وبيرجع بعد الإيقاف لو كان شغال. النجاح بيتقال بس بعد تحقق فعلي من بلد الخروج، ولما الوقت يخلص بيرجّع كل حاجة زي ما كانت.</div>
  <div class="note"><b>وضع بلد الحساب:</b> بيظبط اللي في إيدنا على بروفايل Chrome الأساسي بتاعك (نفس حساباتك وتبويباتك، من غير أي بروفايل جديد): Tor ببلد تختارها + لغة ومنطقة زمنية مطابقة للبلد + حارس WebRTC + حجب الموقع الجغرافي. Chrome هيتقفل ويتفتح لوحده بتبويباته وصفحة فحص تشوف فيها البلد والـIP والإعلانات بنفسك، ولما توقّف الوضع كل حاجة ترجع زي ما كانت بالظبط. بصراحة: ده بيخلي المواقع تشوفك من البلد دي، بس مش بيغيّر بلد حساب جوجل المسجلة — تاريخ الحساب ورقم التليفون ووسيلة الدفع وموقع الموبايل ممكن يفضلوا كاشفين بلدك، والدخول من بلد جديدة ممكن يفعّل تنبيه أمان.</div>
  <div class="note"><b>منع الإعلانات:</b> طبقتين بصراحة: DNS AdGuard بيحجب إعلانات مواقع كتير بس لوحده ما بيحجبش يوتيوب، ومانع جوه المتصفح (uBlock Origin Lite لكروم / uBlock Origin لإيدج) هو اللي بيوقف إعلانات يوتيوب. مفيش وعد بـ100% للأبد — القوائم بتتحدث لوحدها.</div>
 </div>
 </details>

 </section>
 <section class="sec" id="sec-protection"><div id="protMount"></div></section>
 <section class="sec" id="sec-device">
 <div class="panel"><div class="label"> الجهاز — قياس فعلي، بيتحدث وانت في القسم بس</div>
  <div id="devOut" class="note">دوس تحديث…</div>
  <div class="row"><button class="ghost" id="devBtn" style="flex:1"> تحديث القياس</button></div>
 </div>
 </section>
 <section class="sec" id="sec-cleanup">
 <div class="panel"><div class="label"> التنضيف — معاينة الأول، والحذف لحجر قابل للاسترجاع</div>
  <div id="cleanOut" class="note">لسه ما اتفحصش.</div>
  <div class="row">
  <button class="ghost" id="cleanScan" style="flex:1"> افحص</button>
  <button id="cleanDel" style="flex:1;background:linear-gradient(160deg,#8E2440,#5E1628);color:#fff"> نضّف المختار (قابل للاسترجاع)</button>
  <button class="ghost" id="cleanUndo" style="flex:1">↩ استرجع آخر تنضيف</button>
  </div>
  <div id="dupOut" class="note" style="margin-top:10px"></div>
 </div>
 </section>
 <section class="sec" id="sec-startup">
 <div class="panel"><div class="label"> بدء التشغيل — التعطيل محفوظ ويرجع بزرار</div>
  <div id="startupOut" class="note">لسه ما اتفحصش.</div>
  <div class="row"><button class="ghost" id="startupBtn" style="flex:1"> افحص برامج بدء التشغيل</button></div>
 </div>
 </section>
 <section class="sec" id="sec-apps">
 <div class="panel"><div class="label"> البرامج — إلغاء تثبيت رسمي + فحص بقايا</div>
  <input id="appSearch" placeholder="دوّر على برنامج…" style="direction:rtl;text-align:right;margin-bottom:10px">
  <div id="appsOut" class="note">لسه ما اتفحصش.</div>
  <div class="row"><button class="ghost" id="appsBtn" style="flex:1"> افحص البرامج المتثبتة</button></div>
 </div>
 </section>
 <section class="sec" id="sec-study">
 <div class="panel"><div class="label"> المذاكرة — بنظام الأجزاء، والإشعارات تسكت وترجع بعدها</div>
  <div class="bigtime" id="studyTime">--:--</div>
  <div id="studyOut" class="note" style="text-align:center">مقفول.</div>
  <div class="two" style="margin-top:12px">
  <div><label>مدة الجزء (دقيقة)</label><input id="studyMin" type="number" value="25" min="1"></div>
  <div><label>&nbsp;</label><div class="row" style="margin:0"><button id="studyStart" style="flex:1;background:linear-gradient(160deg,#8E2440,#5E1628);color:#fff">▶ ابدأ</button></div></div>
  </div>
  <div class="row">
  <button class="ghost" id="studyNext" style="flex:1">⏭ الجزء اللي بعده</button>
  <button class="ghost" id="studyStop" style="flex:1">⏹ وقّف ورجّع الإشعارات</button>
  </div>
 </div>
 </section>
 <section class="sec" id="sec-tools">
 <div class="cols">
  <div class="col">
  <div class="panel"><div class="label"> لقطة شاشة + حافظة</div>
   <div class="row" style="margin:0"><button class="ghost" id="shotBtn" style="flex:1"> لقطة شاشة (Pictures/ONYX)</button>
   <button class="ghost" id="clipBtn" style="flex:1"> سجل الحافظة</button></div>
   <div id="clipOut" class="note" style="margin-top:8px"></div>
  </div>
  <div class="panel fill"><div class="label"> تحويل صورة PNG ⇄ JPG</div>
   <input id="convPath" placeholder="مسار الصورة الكامل">
   <div class="row"><button class="ghost" id="convPng" style="flex:1">حوّل PNG</button>
   <button class="ghost" id="convJpg" style="flex:1">حوّل JPG</button></div>
   <div id="convOut" class="note" style="margin-top:8px"></div>
  </div>
  </div>
  <div class="col">
  <div class="panel fill"><div class="label"> ملاحظات ومهام (محلي على جهازك)</div>
   <div class="row" style="margin:0"><input id="noteText" placeholder="اكتب ملاحظة أو مهمة…" style="flex:2;direction:rtl;text-align:right">
   <button class="ghost" id="noteAdd">ملاحظة</button><button class="ghost" id="taskAdd">مهمة</button></div>
   <div id="notesOut" class="note" style="margin-top:8px"></div>
  </div>
  </div>
 </div>
 </section>
 <div class="foot"><span>ONYX v3.4.1</span><button id="quit">إغلاق الأداة</button></div>
</div>
<div id="toast"></div>
<script>
const $=id=>document.getElementById(id);
function esc(t){return String(t==null?'':t).replace(/[&<>"']/g,c=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[c]))}
function num(v){const n=Number(v);return isFinite(n)?n:0}
// Per-launch API token: the app opens /?t=<token>, the server plants
// it as an HttpOnly cookie and redirects to a clean "/". If a token
// ever arrives in the fragment instead, keep it in sessionStorage
// (tab-scoped, gone on close), strip it from the address bar, and
// send it as a header on every API call.
let onyxToken='';try{const m=location.hash.match(/[#&]t=([A-Za-z0-9]+)/);if(m){onyxToken=m[1];sessionStorage.setItem('onyxToken',onyxToken);history.replaceState(null,'',location.pathname)}else onyxToken=sessionStorage.getItem('onyxToken')||''}catch(e){}
async function apiFetch(u,opts){opts=opts||{};opts.headers=Object.assign({},opts.headers||{});if(onyxToken)opts.headers['X-ONYX-Token']=onyxToken;return fetch(u,opts)}
const icons={wait:'•',run:'…',ok:'',fail:''};
const countries=[['','أي بلد (الأسرع)'],['us','أمريكا'],['de','ألمانيا'],['nl','هولندا'],['fr','فرنسا'],['gb','بريطانيا'],['ch','سويسرا'],['se','السويد'],['ca','كندا'],['jp','اليابان'],['sg','سنغافورة'],['ae','الإمارات']];
for(const id of['country','devilCountry']){$(id).innerHTML=countries.map(c=>'<option value="'+esc(c[0])+'">'+esc(c[1])+'</option>').join('')}
$('accountCountry').innerHTML=countries.filter(c=>c[0]).map(c=>'<option value="'+esc(c[0])+'">'+esc(c[1])+'</option>').join('');
let toastT;function toast(t){const el=$('toast');el.textContent=t;el.classList.add('show');clearTimeout(toastT);toastT=setTimeout(()=>el.classList.remove('show'),2200)}
document.querySelectorAll('button').forEach(b=>{b.addEventListener('click',()=>{b.classList.add('pressed');setTimeout(()=>b.classList.remove('pressed'),350);if(b.id!=='quit')toast(' '+b.textContent.trim().slice(0,40))})});
let passSaved=false;function needPass(){return !!$('pass').value||passSaved}
function payload(){return{router:$('router').value,user:$('user').value,pass:$('pass').value,wait_sec:+$('wait').value,save:$('save').checked}}
async function post(u,b){const r=await apiFetch(u,{method:'POST',headers:{'Content-Type':'application/json'},body:JSON.stringify(b||{})});return r.json()}
async function refresh(){
 try{const s=await(await apiFetch('/api/state')).json();
 if(s.public_ip)$('ip').textContent=s.public_ip;
 if(s.wan_name)$('wan').textContent=s.wan_name;
 $('steps').innerHTML=(s.steps||[]).map(x=>'<div class="step '+esc(x.state)+'"><span class="ic">'+esc(icons[x.state]||'•')+'</span>'+esc(x.name)+'</div>').join('');
 $('log').textContent=(s.log||[]).join('\n');$('log').scrollTop=1e9;
 $('result').textContent=(s.result||'')+(s.devil_on?(s.devil_until?' — شغال، فاضل '+Math.max(0,Math.ceil((s.devil_until*1000-Date.now())/60000))+' دقيقة ويقف '+new Date(s.devil_until*1000).toLocaleTimeString('ar-EG'):' — شغال دائم'):'');
 $('history').innerHTML=(s.history&&s.history.length)?'آخر تغييرات:<br>'+s.history.slice(0,5).map(esc).join('<br>'):'';
 $('go').disabled=!!s.running;$('go').textContent=s.running?'⏳ بيغيّر الـIP…':' دلوقتي غيّر الـIP';
 $('ready').textContent=s.running?'● شغال…':'● جاهز';
 const ac=s.account_checks||[];const aic={ok:'',warn:'',fail:'',wait:'•'};
 $('accountChecks').innerHTML=(s.account_busy?'⏳ بيظبط الوضع…<br>':'')+ac.map(c=>esc(aic[c.state]||'•')+' <b>'+esc(c.name)+':</b> '+esc(c.detail)).join('<br>');
 $('accountOn').disabled=!!s.account_busy||!!s.account_on;$('accountOff').disabled=!!s.account_busy||!s.account_on;
 const modeNames={speed:' وضع السرعة',privacy:' وضع الخصوصية (Tor)',devil:' وضع العفريت',account:' وضع بلد الحساب','':'مفيش وضع مفعّل'};
 const quicNames={disabled:'QUIC مقفول (لازم مع Tor)','allowed':'QUIC مسموح','allowed-default':'QUIC مسموح (افتراضي المتصفح)',unknown:'QUIC مش معروف'};
 $('modeStatus').innerHTML=(s.mode_busy?'⏳ بيبدّل الوضع وبيتحقق…<br>':'')+'الوضع الحالي: <b>'+esc(modeNames[s.mode]||s.mode||'—')+'</b> · Tor '+(s.tor_on?'شغال':'مقفول')+' · '+esc(quicNames[s.quic]||s.quic||'')+(s.bypass_on?' · تجاوز يوتيوب شغال: يوتيوب شايف IP بتاعك الحقيقي':'');
 const mic={ok:'',warn:'',fail:'',wait:'•'};
 $('modeChecks').innerHTML=(s.mode_checks||[]).map(c=>esc(mic[c.state]||'•')+' <b>'+esc(c.name)+':</b> '+esc(c.detail)).join(' &nbsp;·&nbsp; ');
 if(document.activeElement!==$('bypassToggle'))$('bypassToggle').checked=!!s.bypass_setting;
 $('speedMode').disabled=!!s.mode_busy;$('privacyMode').disabled=!!s.mode_busy;$('newIdentity').disabled=!!s.mode_busy||!s.tor_on;
 if(document.activeElement!==$('blocklistToggle'))$('blocklistToggle').checked=!!s.blocklist_on;
 $('blocklistCount').textContent=s.blocklist_on?'('+s.blocklist_count+' دومين محجوب'+(s.blocklist_source?' — '+s.blocklist_source:'')+')':'';
 const warpSvcNames={running:'خدمة WARP شغالة',stopped:' خدمة WARP واقفة — دوس «شغّل خدمة WARP»',disabled:' خدمة WARP معطّلة (Disabled) — دوس «شغّل خدمة WARP» ووافق على UAC','not-installed':'WARP مش متثبت',unknown:'حالة خدمة WARP مش معروفة'};
 $('warpStatus').textContent='WARP: '+(s.warp_on?'متصل ':'مش متصل')+' · '+(warpSvcNames[s.warp_service]||s.warp_service||'');
 if(document.activeElement!==$('ksToggle'))$('ksToggle').checked=!!s.killswitch_on;
 $('ksStatus').textContent=s.killswitch_live?' Kill switch مطبق دلوقتي على الفايروول':(s.killswitch_on?'Kill switch مفعّل كإعداد — هيتطبق أول ما Tor يشتغل':'Kill switch مقفول');
 $('adblockStatus').textContent=s.adblock_on?' منع الإعلانات شغال — لو يوتيوب لسه فيه إعلان، اقفل المتصفح وافتحه تاني':'منع الإعلانات مقفول';
 $('stMode').textContent=modeNames[s.mode]||s.mode||'—';
 if(s.public_ip)$('stIp').textContent=s.public_ip;
 const prot=[];if(s.adblock_on)prot.push(' إعلانات ');if(s.killswitch_live)prot.push(' Kill switch مطبق');else if(s.killswitch_on)prot.push(' Kill switch');if(s.blocklist_on)prot.push(' '+s.blocklist_count);if(s.tor_on)prot.push(' Tor ');
 $('stProt').textContent=prot.length?prot.join(' · '):'مش مفعّلة';$('stProt').className='statv '+(prot.length?'good':'dim');
 $('hMode').textContent=modeNames[s.mode]||'—';if(s.public_ip)$('hIp').textContent=s.public_ip;$('hProt').textContent=$('stProt').textContent;$('hProt').className=$('stProt').className;$('hPing').textContent=$('stPing').textContent;$('homeLog').textContent=(s.log||[]).slice(-6).join('\n');
 $('protSummary').innerHTML='Kill switch: '+(s.killswitch_live?'<b>مطبق دلوقتي على الفايروول</b>':(s.killswitch_on?'مفعّل، هيتطبق أول ما Tor يشتغل':'مقفول'))+'<br>قائمة الدومينات الخبيثة: '+(s.blocklist_on?'<b>'+num(s.blocklist_count)+' دومين محجوب</b>':'مقفولة')+'<br>Tor: '+(s.tor_on?'<b>شغال</b>':'مقفول')+' · منع الإعلانات: '+(s.adblock_on?'<b>شغال</b>':'مقفول');
 }catch(e){}
}
$('go').onclick=async()=>{if(!needPass()){alert('اكتب باسورد الراوتر');return}await post('/api/change',payload());refresh()};
$('reconnect').onclick=async()=>{if(!needPass()){alert('اكتب باسورد الراوتر');return}await post('/api/reconnect',payload());refresh()};
$('check').onclick=async()=>{const r=await post('/api/ip');$('ip').textContent=r.ok?r.ip:'مش متصل';refresh()};
$('diag').onclick=async()=>{if(!needPass()){alert('اكتب باسورد الراوتر');return}$('result').textContent='بشخّص… استنى ثواني';await post('/api/diagnose',payload());refresh()};
$('hunt').onclick=async()=>{if(!needPass()){alert('اكتب باسورد الراوتر');return}await post('/api/hunt',{...payload(),target_ms:40,tries:5});refresh()};
$('auto').onchange=async()=>{const m=+$('auto').value;if(m>0&&!needPass()){alert('اكتب باسورد الراوتر');$('auto').value=0;return}await post('/api/auto',{...payload(),minutes:m});refresh()};
$('accountOn').onclick=async()=>{await post('/api/account',{action:'start',country:$('accountCountry').value});refresh()};
$('accountOff').onclick=async()=>{await post('/api/account',{action:'stop'});refresh()};
$('torOn').onclick=async()=>{await post('/api/tor',{action:'start',country:$('country').value});refresh()};
$('torOff').onclick=async()=>{await post('/api/tor',{action:'stop'});refresh()};
$('warpOn').onclick=async()=>{await post('/api/warp',{action:'connect'});refresh()};
$('warpOff').onclick=async()=>{await post('/api/warp',{action:'disconnect'});refresh()};
$('warpDl').onclick=async()=>{await post('/api/warp',{action:'download'})};
$('warpFix').onclick=async()=>{await post('/api/warp',{action:'fix-service'});toast('بيشغّل خدمة WARP — وافق على UAC لو ظهر');refresh()};
document.querySelectorAll('.dns').forEach(b=>b.onclick=async()=>{await post('/api/dns',{preset:b.dataset.p});refresh()});
$('checkAll').onclick=async()=>{$('checkOut').textContent='بفحص…';const r=await(await apiFetch('/api/check')).json();
 $('checkOut').innerHTML='الـIP: <b dir="ltr">'+esc(r.ip||'—')+'</b> · البلد: '+esc(r.country||'—')+' '+esc(r.city||'')+' · الشركة: '+esc(r.isp||'—')+'<br>IPv6: <span dir="ltr">'+esc(r.ipv6||'مش ظاهر (كويس للتخفي)')+'</span> · البينج: '+(r.ping_ms>=0?num(r.ping_ms)+'ms':'—');$('stCountry').textContent=(r.country||'—')+(r.city?' · '+r.city:'');$('stCountry').className='statv';if(r.ping_ms>=0){$('stPing').textContent=r.ping_ms+'ms';$('stPing').className='statv'}if(r.ip)$('stIp').textContent=r.ip};
$('devilMin').onchange=()=>{$('devilCustom').style.display=$('devilMin').value=='-1'?'block':'none';if($('devilMin').value=='-1')$('devilCustom').focus()};
$('devilOn').onclick=async()=>{await post('/api/devil',{...payload(),action:'on',country:$('devilCountry').value,minutes:($('devilMin').value=='-1'?Math.max(1,+$('devilCustom').value||0):+$('devilMin').value)});refresh()};
$('devilOff').onclick=async()=>{await post('/api/devil',{action:'off'});refresh()};
$('copyLog').onclick=async()=>{try{await navigator.clipboard.writeText($('log').textContent);toast('اللوج اتنسخ — الصقه في الشات')}catch(e){}};
$('adblockOn').onclick=async()=>{await post('/api/adblock',{action:'on'});refresh()};
$('adblockOff').onclick=async()=>{await post('/api/adblock',{action:'off'});refresh()};
$('storeChrome').onclick=async()=>{await post('/api/adblock',{action:'store-chrome'});refresh()};
$('storeEdge').onclick=async()=>{await post('/api/adblock',{action:'store-edge'});refresh()};
$('storeFirefox').onclick=async()=>{await post('/api/adblock',{action:'store-firefox'});refresh()};
$('speedMode').onclick=async()=>{await post('/api/mode',{mode:'speed'});refresh()};
$('privacyMode').onclick=async()=>{await post('/api/mode',{mode:'privacy',country:$('country').value});refresh()};
$('bypassToggle').onchange=async()=>{await post('/api/bypass',{on:$('bypassToggle').checked});refresh()};
$('newIdentity').onclick=async()=>{await post('/api/new-identity',{country:$('country').value});refresh()};
$('ytTest').onclick=async()=>{const r=await post('/api/youtube-test');$('ytOut').innerHTML='▶ فتحت فيديو الاختبار في '+esc(r.opened_in)+'. '+esc(r.expectation);refresh()};
$('dnsFastest').onclick=async()=>{await post('/api/dns-fastest');refresh()};
$('dnsRestore').onclick=async()=>{await post('/api/dns-restore');refresh()};
$('dnsFlush').onclick=async()=>{const r=await post('/api/dns-flush');toast(r.ok?' كاش DNS اتمسح':' '+(r.error||'فشل'));refresh()};
function pingLine(label,p){return p&&p.ok?label+': متوسط <b>'+p.avg_ms.toFixed(0)+'ms</b> (أقل '+p.min_ms.toFixed(0)+' / أعلى '+p.max_ms.toFixed(0)+') · اهتزاز '+p.jitter_ms.toFixed(0)+'ms · فقد '+p.loss_pct.toFixed(0)+'% ('+num(p.received)+'/'+num(p.sent)+')':label+': '+esc(p?p.error:'مش متاح')}
async function runMetrics(dl){$('metricsOut').textContent='بقيس فعليًا… البينج وDNS وسحب الخلفية بياخدوا ثواني'+(dl?' وعينة التنزيل لحد 15 ثانية':'');
 const r=await post('/api/metrics',{download:dl});let h=' قياس '+esc(r.measured_at)+' — الوضع: '+esc(r.mode||'مفيش')+' · Tor '+(r.tor_on?'شغال':'مقفول')+'<br>';
 h+=pingLine('بينج الراوتر ('+esc(r.gateway||'؟')+')',r.ping_gateway)+'<br>'+pingLine('بينج 1.1.1.1',r.ping_cloudflare)+'<br>';
 h+='<b>DNS (وسيط 3 محاولات):</b><br>'+(r.dns||[]).map(d=>d.ok?'• '+esc(d.name)+' <span dir="ltr">'+esc(d.server)+'</span>: <b>'+d.median_ms.toFixed(1)+'ms</b>':'• '+esc(d.name)+' <span dir="ltr">'+esc(d.server)+'</span>: '+esc(d.error)).join('<br>')+'<br><span>'+esc(r.dns_note)+'</span><br>';
 if(r.adapters&&r.adapters.length)h+='<b>كروت الشبكة:</b><br>'+r.adapters.map(a=>'• '+esc(a.name)+' — '+esc(a.link_speed)+' · توفير الطاقة: '+esc(a.power_save)).join('<br>')+'<br>';
 else if(r.adapter_error)h+='كروت الشبكة: '+esc(r.adapter_error)+'<br>';
 if(r.processes&&r.processes.length)h+='<b>أكتر برامج ساحبة في الخلفية:</b><br>'+r.processes.map(p=>'• '+esc(p.name)+': '+(p.io_bytes_sec/1048576).toFixed(2)+' MB/s IO · '+num(p.connections)+' اتصال TCP').join('<br>')+'<br><span>'+esc(r.process_note)+'</span><br>';
 else if(r.process_error)h+='سحب الخلفية: '+esc(r.process_error)+'<br>';
 if(r.download)h+=r.download.ok?'⬇ سرعة التنزيل التقريبية: <b>'+r.download.mbps.toFixed(1)+' Mbps</b> ('+(r.download.bytes/1048576).toFixed(1)+' ميجا في '+r.download.seconds.toFixed(1)+' ثانية)<br><span>'+esc(r.download.label)+'</span>':'⬇ عينة التنزيل: '+esc(r.download.error);
 if(r.ping_cloudflare&&r.ping_cloudflare.ok){$('stPing').textContent=r.ping_cloudflare.avg_ms.toFixed(0)+'ms';$('stPing').className='statv'}if(r.download&&r.download.ok){$('stSpeed').textContent=r.download.mbps.toFixed(1)+' Mbps';$('stSpeed').className='statv'}
 $('metricsOut').innerHTML=h;refresh()}
$('metricsBtn').onclick=()=>runMetrics(false);
$('metricsDl').onclick=()=>runMetrics(true);
$('defStatus').onclick=async()=>{const r=await post('/api/defender',{action:'status'});const d=r.status;
 $('defOut').innerHTML=d.ok?('Defender: خدمة '+(d.service_enabled?'شغالة':'واقفة')+' · حماية فورية <b>'+(d.realtime_on?'شغالة ':'مقفولة ')+'</b> · التعريفات من '+esc(d.definitions_at)+(d.definitions_age_hours>=0?' (من '+num(d.definitions_age_hours)+' ساعة)':'')+' · إصدار '+esc(d.signature_version)+'<br>آخر فحص سريع: '+(d.quick_scan_end?('خلص '+esc(d.quick_scan_end)):(d.quick_scan_age_days>=0?'من '+num(d.quick_scan_age_days)+' يوم':'مش معروف/محصلش'))+' · آخر فحص كامل: '+(d.full_scan_age_days>=0?'من '+num(d.full_scan_age_days)+' يوم':'مش معروف/محصلش')+(r.scan_running?'<br>⏳ في فحص شغال دلوقتي…':'')+(r.scan_result?'<br>'+esc(r.scan_result):'')):' '+esc(d.error);refresh()};
$('defQuick').onclick=async()=>{await post('/api/defender',{action:'quick'});$('defOut').textContent='⏳ فحص Defender السريع بدأ — تابع اللوج، ودوس «حالة Defender» بعد شوية للنتيجة';refresh()};
$('defCustom').onclick=async()=>{if(!$('defPath').value.trim()){alert('اكتب المسار الأول');return}const r=await post('/api/defender',{action:'custom',path:$('defPath').value.trim()});$('defOut').textContent=r.ok?'⏳ الفحص المخصص بدأ — تابع اللوج':' '+(r.error||'فشل');refresh()};
$('heurBtn').onclick=async()=>{$('heurOut').textContent='بدوّر على علامات مشبوهة…';const r=await post('/api/heuristic');
 $('heurOut').innerHTML=(r.findings&&r.findings.length?r.findings.map(f=>' <b>'+esc(f.where)+':</b> <span dir="ltr">'+esc(f.what)+'</span> — '+esc(f.reason)).join('<br>'):' ملقيتش علامات مشبوهة في التنزيلات وبدء التشغيل')+'<br><span>'+esc(r.note)+'</span>';refresh()};
$('blocklistToggle').onchange=async()=>{await post('/api/blocklist',{on:$('blocklistToggle').checked});refresh()};
$('leakBtn').onclick=async()=>{$('leakOut').textContent='بفحص التسريب…';const r=await post('/api/leak-check');const lic={pass:'',fail:'',warn:''};
 $('leakOut').innerHTML=(r.checks||[]).map(c=>esc(lic[c.state]||'•')+' <b>'+esc(c.name)+':</b> '+esc(c.detail)).join('<br>');refresh()};
$('ksToggle').onchange=async()=>{await post('/api/killswitch',{action:$('ksToggle').checked?'on':'off'});refresh()};
$('ksRestore').onclick=async()=>{await post('/api/killswitch',{action:'restore'});refresh()};
$('scanBtn').onclick=async()=>{$('scanOut').textContent='بفحص Defender والفايروول وUAC وSMBv1 وRDP والمنافذ والمشاركات…';const r=await post('/api/security-scan');const sic={ok:'',warn:'',fail:'',unknown:'؟'};
 $('scanOut').innerHTML=(r.checks||[]).map(c=>esc(sic[c.state]||'؟')+' <b>'+esc(c.name)+':</b> '+esc(c.detail)+(c.fix?' <button class="ghost fixbtn" data-fix="'+esc(c.fix)+'" style="padding:4px 10px;font-size:13px">صلّح</button>':'')).join('<br>');
 document.querySelectorAll('.fixbtn').forEach(b=>b.onclick=async()=>{await post('/api/security-fix',{fix:b.dataset.fix});toast('بيتنفذ الإصلاح — وافق على UAC لو ظهر');refresh()});refresh()};
$('quit').onclick=async()=>{await post('/api/quit');document.body.innerHTML='<div style="color:#fff;text-align:center;margin-top:80px;font-size:20px">الأداة اتقفلت.</div>'};
apiFetch('/api/settings').then(r=>r.json()).then(s=>{if(s.router)$('router').value=s.router;if(s.user)$('user').value=s.user;passSaved=!!s.pass_set;if(passSaved)$('pass').placeholder='محفوظ على الجهاز — سيبه فاضي أو اكتب واحد جديد'});
post('/api/ip').then(r=>{if(r.ok)$('ip').textContent=r.ip});

// ---- v3.4.0 sections ----
const secIcons={network:'<svg class="icn" viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c3 3.5 3 14.5 0 18M12 3c-3 3.5-3 14.5 0 18"/></svg>',protection:'<svg class="icn" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3l8 3v6c0 5-3.5 8-8 9-4.5-1-8-4-8-9V6z"/><path d="M9 12l2 2 4-4"/></svg>',device:'<svg class="icn" viewBox="0 0 24 24" aria-hidden="true"><rect x="3" y="5" width="18" height="12" rx="2"/><path d="M9 21h6M12 17v4"/></svg>',cleanup:'<svg class="icn" viewBox="0 0 24 24" aria-hidden="true"><path d="M4 7h16M9 7V4h6v3M6 7l1 13h10l1-13M10 11v6M14 11v6"/></svg>',startup:'<svg class="icn" viewBox="0 0 24 24" aria-hidden="true"><path d="M5 15c-1.5 1.2-2 5-2 5s3.8-.5 5-2"/><path d="M12 15c5-3 7-8 7-12-4 0-9 2-12 7l-2 5 5-2z"/><circle cx="14" cy="9" r="2"/></svg>',apps:'<svg class="icn" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3l8 4.5v9L12 21l-8-4.5v-9z"/><path d="M4 7.5l8 4.5 8-4.5M12 12v9"/></svg>',study:'<svg class="icn" viewBox="0 0 24 24" aria-hidden="true"><path d="M4 5a2 2 0 012-2h13v16H6a2 2 0 00-2 2z"/><path d="M4 19a2 2 0 012-2h15"/></svg>',tools:'<svg class="icn" viewBox="0 0 24 24" aria-hidden="true"><path d="M14 7a4 4 0 015.6-3.7L16 7l2 2 3.7-3.6A4 4 0 0118 11l-9.5 9.5a2.1 2.1 0 01-3-3z"/></svg>'};
const secMeta=[['network','الشبكة','الأوضاع وتغيير IP وTor'],['protection','الحماية','Defender والتسريب والفايروول'],['device','الجهاز','معالج ورام وبطارية وقرص'],['cleanup','التنضيف','مؤقتات ومكررات بمعاينة'],['startup','بدء التشغيل','مين بيفتح مع الويندوز'],['apps','البرامج','إلغاء تثبيت وبقايا'],['study','المذاكرة','أجزاء وإشعارات ساكتة'],['tools','الأدوات','لقطة وحافظة وملاحظات وتحويل']];
let curSec='home',loaded={};
function showSection(id){curSec=id;document.querySelectorAll('.sec').forEach(x=>x.classList.toggle('on',x.id=='sec-'+id));
 document.querySelectorAll('#nav button').forEach(b=>b.classList.toggle('active',b.dataset.sec==id));
 if(!loaded[id]){loaded[id]=1;if(id=='device')loadDevice();if(id=='cleanup')loadCleanup();if(id=='startup')loadStartup();if(id=='apps')loadApps();if(id=='tools')loadNotes();if(id=='study')loadStudy()}}
document.querySelectorAll('#nav button').forEach(b=>b.onclick=()=>showSection(b.dataset.sec));
// move full-protection fold into protection section
(function(){const folds=document.querySelectorAll('.foldgrid details.panel');if(folds[0]){folds[0].open=true;const h=folds[0].querySelector('.hint');if(h)h.remove();$('protMount').appendChild(folds[0])}})();
function fmtMB(b){return (b/1048576).toFixed(0)+' MB'}
async function loadHome(){try{const r=await(await apiFetch('/api/home')).json();const sm=r.summaries||{};
 $('homeCards').innerHTML=secMeta.map(m=>'<div class="panel homecard" data-go="'+esc(m[0])+'"><div class="t">'+esc(m[1])+'</div><div class="s">'+esc(sm[m[0]]||m[2])+'</div></div>').join('');
 document.querySelectorAll('[data-go]').forEach(c=>c.onclick=()=>showSection(c.dataset.go));
 if(r.device){$('hCpu').textContent=r.device.cpu_pct+'% · '+r.device.ram_free_gb+'GB فاضية';$('hCpu').className='statv';
 const d=(r.device.disks||[])[0];$('hBat').textContent=(r.device.battery_pct!=null?r.device.battery_pct+'%':'من غير بطارية')+(d?' · '+d.drive+' '+d.free_gb+'GB فاضية':'');$('hBat').className='statv'}
}catch(e){}}
$('qSpeed').onclick=async()=>{await post('/api/mode',{mode:'speed'});refresh()};
$('qPrivacy').onclick=async()=>{await post('/api/mode',{mode:'privacy',country:$('country').value});refresh()};
$('qCleanup').onclick=()=>showSection('cleanup');
$('qStudy').onclick=()=>showSection('study');
async function loadDevice(){const r=await post('/api/device');if(!r.ok){$('devOut').textContent=' '+(r.error||'فشل القياس');return}const d=r.device;
 const ramPct=d.ram_total_gb?Math.round(100*(1-d.ram_free_gb/d.ram_total_gb)):0;
 $('devOut').innerHTML='المعالج: <b>'+num(d.cpu_pct)+'%</b><div class="bar"><i style="width:'+Math.min(100,Math.max(0,num(d.cpu_pct)))+'%"></i></div>'+
 'الرام: <b>'+ramPct+'%</b> ('+num(d.ram_free_gb)+'GB فاضية من '+num(d.ram_total_gb)+'GB)<div class="bar"><i style="width:'+ramPct+'%"></i></div>'+
 (d.battery_pct!=null?'البطارية: <b>'+num(d.battery_pct)+'%</b>'+(d.battery_charging?' (بتشحن)':'')+'<br>':'')+
 (d.temp_c!=null?'الحرارة: <b>'+num(d.temp_c)+'°C</b><br>':'الحرارة: مش متاحة من الجهاز<br>')+
 (d.disks||[]).map(x=>'القرص '+esc(x.drive)+': <b>'+num(x.free_gb)+'GB فاضية</b> من '+num(x.total_gb)+'GB').join('<br>')+
 ((d.warnings&&d.warnings.length)?'<br><b style="color:#FFB4A2"> '+d.warnings.map(esc).join('<br> ')+'</b>':'<br> مفيش علامات تجميد دلوقتي')+
 '<br><b>أتقَل برامج:</b><br>'+(d.top_processes||[]).map(p=>'• '+esc(p.name)+': '+num(p.ram_mb)+'MB رام').join('<br>');
 loadHome()}
$('devBtn').onclick=loadDevice;
async function loadCleanup(){$('cleanOut').textContent='بفحص…';const r=await post('/api/cleanup',{action:'scan'});
 $('cleanOut').innerHTML=(r.categories||[]).map(c=>'<div class="listrow"><span>'+(c.id=='downloads'?'':'<input type="checkbox" class="cleanChk" value="'+esc(c.id)+'" checked style="width:auto"> ')+esc(c.name)+'</span><b><span class="num" dir="ltr">'+fmtMB(num(c.bytes))+'</span> · <span class="num" dir="ltr">'+num(c.files)+'</span> ملف</b></div>').join('');
 $('dupOut').innerHTML=(r.duplicates&&r.duplicates.length)?'<b>ملفات مكررة في التنزيلات:</b><br>'+r.duplicates.map(g=>'<span class="num" dir="ltr">'+fmtMB(num(g.size))+' x '+num(g.files.length)+'</span>'+':<br>'+g.files.map(f=>'<span dir="ltr">'+esc(f)+'</span>').join('<br>')).join('<br>'):'مفيش ملفات مكررة في التنزيلات.';
 loadHome()}
$('cleanScan').onclick=loadCleanup;
$('cleanDel').onclick=async()=>{const ids=[...document.querySelectorAll('.cleanChk:checked')].map(x=>x.value);
 if(!ids.length){alert('اختار قسم الأول');return}if(!confirm('هيتنقل المختار لحجر قابل للاسترجاع. متأكد؟'))return;
 const r=await post('/api/cleanup',{action:'delete',ids});toast(r.ok?' اتنضف '+fmtMB(r.freed_bytes):' فشل');loadCleanup();refresh()};
$('cleanUndo').onclick=async()=>{const r=await post('/api/cleanup',{action:'undo'});toast('↩ رجع '+r.restored+' عنصر');loadCleanup();refresh()};
async function loadStartup(){const r=await post('/api/startup',{action:'list'});const items=(r.data&&r.data.items)||[];
 $('startupOut').innerHTML=r.ok?(items.length?items.map(i=>'<div class="listrow"><span><b>'+esc(i.name)+'</b> ('+(i.scope=='machine'?'كل المستخدمين':'انت')+')<br><span dir="ltr" style="color:#9A858C;font-size:12px">'+esc(i.command)+'</span></span>'+(i.scope=='user'?'<button class="ghost" data-su="'+esc(i.name)+'" data-en="'+(i.enabled?0:1)+'">'+(i.enabled?'عطّل':'فعّل')+'</button>':'')+'</div>').join(''):'مفيش برامج بدء تشغيل.'):(' '+esc(r.error));
 document.querySelectorAll('[data-su]').forEach(b=>b.onclick=async()=>{await post('/api/startup',{action:b.dataset.en=='1'?'enable':'disable',name:b.dataset.su});loadStartup();refresh()});loadHome()}
$('startupBtn').onclick=loadStartup;
let allApps=[];
async function loadApps(){const r=await post('/api/apps',{action:'list'});allApps=(r.data&&r.data.apps)||[];renderApps();loadHome()}
function renderApps(){const q=($('appSearch').value||'').toLowerCase();
 const list=allApps.filter(a=>!q||a.name.toLowerCase().includes(q)).slice(0,80);
 $('appsOut').innerHTML=list.length?list.map((a,i)=>'<div class="listrow"><span><b>'+esc(a.name)+'</b> '+esc(a.version)+(a.size_mb?' · '+num(a.size_mb)+'MB':'')+'</span><span><button class="ghost" data-left="'+i+'">بقايا؟</button> <button class="ghost" data-un="'+i+'">إلغاء تثبيت</button></span></div>').join(''):'مفيش نتائج.';
 document.querySelectorAll('[data-un]').forEach(b=>b.onclick=async()=>{const a=list[+b.dataset.un];if(!confirm('إلغاء تثبيت '+a.name+' بالمثبت الرسمي بتاعه؟'))return;await post('/api/apps',{action:'uninstall',id:a.id,name:a.name});refresh()});
 document.querySelectorAll('[data-left]').forEach(b=>b.onclick=async()=>{const a=list[+b.dataset.left];const r=await post('/api/apps',{action:'leftovers',name:a.name});alert(r.leftovers&&r.leftovers.length?'مجلدات ممكن تكون بقايا:\n'+r.leftovers.join('\n'):'مفيش بقايا واضحة لـ'+a.name)})}
$('appsBtn').onclick=loadApps;$('appSearch').oninput=renderApps;
async function loadStudy(){const r=await post('/api/study',{action:'state'});
 $('studyOut').textContent=r.on?('شغال — الجزء '+r.part+' ('+r.part_min+' دقيقة)، الإشعارات ساكتة'):'مقفول.';
 studyEnd=r.on?Date.now()+(r.remain_sec||0)*1000:0;tickStudy()}
let studyEnd=0;function tickStudy(){if(!studyEnd){$('studyTime').textContent='--:--';return}const left=Math.max(0,Math.round((studyEnd-Date.now())/1000));$('studyTime').textContent=String(Math.floor(left/60)).padStart(2,'0')+':'+String(left%60).padStart(2,'0')}
setInterval(tickStudy,1000);
$('studyStart').onclick=async()=>{const r=await post('/api/study',{action:'start',part_min:+$('studyMin').value||25});if(!r.ok)alert(r.error);loadStudy();refresh()};
$('studyNext').onclick=async()=>{await post('/api/study',{action:'next'});loadStudy();refresh()};
$('studyStop').onclick=async()=>{await post('/api/study',{action:'stop'});loadStudy();refresh()};
setInterval(()=>{if(curSec=='study')loadStudy();if(curSec=='device')loadDevice()},15000);
$('shotBtn').onclick=async()=>{const r=await post('/api/tools',{action:'screenshot'});toast(r.ok?' اتحفظت: '+r.path:' '+r.error);refresh()};
$('clipBtn').onclick=async()=>{const r=await post('/api/tools',{action:'clipboard'});
 $('clipOut').innerHTML=(r.history||[]).map((h,i)=>'<div class="listrow"><span>'+esc(h.slice(0,80))+'</span><button class="ghost" data-clip="'+i+'">انسخ</button></div>').join('')||'الحافظة فاضية.';
 window._clip=r.history||[];document.querySelectorAll('[data-clip]').forEach(b=>b.onclick=async()=>{await post('/api/tools',{action:'clipboard-set',text:window._clip[+b.dataset.clip]});toast(' اتنسخ')})};
async function loadNotes(){const r=await post('/api/tools',{action:'notes'});renderNotes(r.notes)}
function renderNotes(n){$('notesOut').innerHTML=(n||[]).map(x=>'<div class="listrow"><span>'+(x.kind=='task'?(x.done?' ':' '):' ')+esc(x.text)+'</span><span>'+(x.kind=='task'?'<button class="ghost" data-nt="'+esc(x.id)+'">تم/رجوع</button> ':'')+'<button class="ghost" data-nd="'+esc(x.id)+'">حذف</button></span></div>').join('')||'مفيش ملاحظات لسه.';
 document.querySelectorAll('[data-nt]').forEach(b=>b.onclick=async()=>{const r=await post('/api/tools',{action:'note-toggle',id:+b.dataset.nt});renderNotes(r.notes)});
 document.querySelectorAll('[data-nd]').forEach(b=>b.onclick=async()=>{const r=await post('/api/tools',{action:'note-delete',id:+b.dataset.nd});renderNotes(r.notes)})}
async function addNote(kind){if(!$('noteText').value.trim())return;const r=await post('/api/tools',{action:'note-add',text:$('noteText').value.trim(),kind});$('noteText').value='';renderNotes(r.notes)}
$('noteAdd').onclick=()=>addNote('note');$('taskAdd').onclick=()=>addNote('task');
async function conv(fmt){if(!$('convPath').value.trim()){alert('اكتب مسار الصورة');return}const r=await post('/api/tools',{action:'convert',path:$('convPath').value.trim(),format:fmt});$('convOut').textContent=r.ok?' '+r.path:' '+r.error;refresh()}
$('convPng').onclick=()=>conv('png');$('convJpg').onclick=()=>conv('jpg');

// network tabs
(function(){const sec=$('sec-network');const kids=[...sec.children].filter(e=>e.id!='netTabs');
 const groups={modes:[],router:[],measure:[],log:[]};
 kids.forEach((e,i)=>{let g='log';if(e.classList.contains('stats')||e.classList.contains('modes')||e.classList.contains('modebar'))g='modes';
  else if(e.classList.contains('cols'))g='router';else if(e.classList.contains('foldgrid'))g='measure';
  e.dataset.tab=g;groups[g].push(e)});
 // cols holds both router (col1) and measure (col2): split by column
 const cols=sec.querySelector('.cols');if(cols&&cols.children[1])cols.children[1].dataset.tab='measure';
 document.querySelectorAll('#netTabs button').forEach(b=>b.onclick=()=>{
  document.querySelectorAll('#netTabs button').forEach(x=>x.classList.toggle('active',x==b));
  kids.forEach(e=>{if(e.classList.contains('cols')){e.style.display='';[...e.children].forEach(c=>c.style.display=(b.dataset.tab=='router'&&c==e.children[0])||(b.dataset.tab=='measure'&&c==e.children[1])?'':'none');if(b.dataset.tab!='router'&&b.dataset.tab!='measure')e.style.display='none'}
   else e.style.display=e.dataset.tab==b.dataset.tab?'':'none'})});
 document.querySelector('#netTabs button').click()})();
loadHome();

refresh();setInterval(refresh,2500);
</script></body></html>`
