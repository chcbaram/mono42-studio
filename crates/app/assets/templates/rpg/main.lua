-- main.lua — RPG 킷으로 만든 게임.
--   story.lua : 이야기 · 방 · 사람 · 적 · 아이템 · 기술 · 대사 스크립트  ← 대부분 여기만 고친다
--   art.lua   : 그림 · 바닥 타일
--   rpg.lua   : 엔진 (이동 · 대화 · 전투 · 저장). 보통 고치지 않는다
local rpg = require("rpg")
rpg.start(require("story"), require("art"))
