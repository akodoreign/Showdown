"""Fighter voices (Japanese and English sets) with Qwen3-TTS, run in its own venv, ONE model on the GPU at a time:
  1. VoiceDesign (Qwen3-TTS-12Hz-1.7B-VoiceDesign) designs each fighter's voice from a description guessed from
     their bust -> one reference clip per fighter and language (art/voice/<lang>/<id>_ref.wav).
  2. Base (Qwen3-TTS-12Hz-1.7B-Base) clones that reference for every line, so a fighter keeps one voice.
Output: assets/voice/<lang>/<id>/<line>_<k>.ogg + voice.json {line: takes}. js/audio.js plays them.

  C:\\AI\\tts\\venv\\Scripts\\python.exe tools/gen_voices.py [design|lines|all] [ids...]
"""
import json
import os
import subprocess
import sys
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parent.parent
STAGE = os.environ.get("SHOWDOWN_VOICE_STAGE")
REF = Path(STAGE) / "references" if STAGE else ROOT / "art" / "voice"
OUT = Path(STAGE) / "clips" if STAGE else ROOT / "assets" / "voice"
FFMPEG = None

# voice descriptions, guessed from each fighter's bust (age, build, bearing) and their lines
DESC = {
    "natsuko": "A young adult tomboy frontier scout with a warm lower-middle speaking voice, full resonant vowels and a little natural husk. Close, clean studio dialogue. She sounds athletic, quick-witted, and game for trouble. Give the opening line a dry half-smile and a loose conversational rhythm. Then perk up and hit the last challenge with a quick burst of scrappy energy. Keep the warmth and a grounded chest register even when she gets excited.",
    "rensei": "A refined young man around twenty, aloof noble duelist, smooth light tenor, precise and calm, faintly haughty.",
    "gendo": "A man in his early thirties, dry analytical magistrate, measured baritone, crisp enunciation, wry and sardonic.",
    "shizue": "A tall woman in her late twenties, a general's tactician, warm firm alto, commanding and composed with a hint of playfulness.",
    "haruki": "A young man around twenty, earnest gentle scholar-priest, warm soft tenor, kind, a little breathless when he shouts.",
    "mitsue": "A young woman, sly seductive ninja, low husky voice, teasing and purring, mocking.",
    "tamotsu": "A bearded man in his forties, jovial merchant diplomat, rich warm baritone, friendly and smooth, a touch theatrical.",
    "sayo": "A small young woman around eighteen, blunt village herbalist, bright slightly raspy voice, practical and plain-spoken.",
    "yosai": "An older male monk in his late sixties, a warm resonant low baritone with a little weathered grain. Patient and wise, with an amused glint and dry comic timing. Speak at an easy pace, with a smile audible on the last phrase.",
    "sachiko": "A seasoned woman in her forties with a weathered, full contralto. Act as a fortress captain on the battlements in the middle of a desperate assault. Give each short order as a real, fierce rallying shout. Breathe hard, catch the line for a moment, and drive the last words out with rising force. Her chest resonance stays rough and strong as she reaches up into a full-throated battle cry. Close dry studio dialogue.",
    "yasurugi": "A man in his thirties, cold silent swordsman, very quiet low flat voice, nearly a whisper, emotionless and controlled.",
    "shogen": "An old man in his sixties, grizzled war general, deep gravelly commanding bass, stern and weathered.",
    "akuro": "A man in his forties, menacing traitor monk, deep growling voice, dark, contemptuous and intimidating.",
    "chihaya": "A young woman in her twenties, quick brash pirate, fast lively voice, cocky and playful, snappy delivery.",
    "katsuo": "A tall man in his thirties, cold sinister blood sorcerer, silky smooth low voice, calm, menacing and unsettling.",
}
SHOUT = "Shouting in the heat of a sword fight. "
# every fighter's reference is designed hyped (the user: "they should sound excited to use their specials ... like
# Sachiko"), so every cloned line carries that energy; Yasurugi stays quiet, but intense
HYPE = ("Fired up and excited in the middle of a fierce sword fight, shouting with passion and full energy, "
        "natural human delivery with strong emotion. ")
HYPE_QUIET = "In a deadly duel, intense and focused, low and controlled, natural human delivery. "
# English pronunciation spellings (the user: Hiruma is said "Huh-room-ah")
SAY_EN = {"Hiruma": "Huh-room-ah"}

SIGNATURE = {
    "natsuko": {
        "ja": {"intro": ["よし、いくぞ！", "遠慮すんなよ。"], "rage": ["今のは効いた。次はこっちだ！"]},
        "en": {"intro": ["All right. Let's go!", "Come on. Keep up!"], "rage": ["That one landed. My turn!"],
               "special0": ["Spear throw!"]},
    },
    "yosai": {
        "ja": {"intro": ["肩の力を抜きなさい。私もそうする。", "さて、何か学べるといいな。お互いにね。"],
               "rage": ["ほう。まだ熱くなれるとはな。"],
               "win": ["上出来だ。私が死んだら、もっと背が高かったと伝えておくれ。"]},
        "en": {"intro": ["Take a breath. At my age, I take two.", "Let's see what we can learn. Both of us."],
               "rage": ["Ah. So I can still get heated."]},
    },
    "sachiko": {
        "ja": {"intro": ["全員、構えろ！　この壁は私たちが守る！", "私に続け！　一歩も引くな！"],
               "rage": ["私はまだ立っている！　かかってこい！"]},
        "en": {"intro": ["Hold the line! We ARE the Wall!", "With me! Stand and FIGHT!"],
               "rage": ["I'm still standing! Come on, then!"]},
    },
}

SIGNATURE_REFERENCE = {
    "natsuko": {"ja": "ヒルマ・ナツコだ。足音、聞こえたぞ。さあ、ついてこい！",
                "en": "Hiruma Natsuko. I heard those boots from a mile off. Come on, keep up!"},
    "yosai": {"ja": "トガシ・ヨウサイだ。まずは深呼吸だな。私の歳だと、二回はいるがね。",
              "en": "Togashi Yosai. First, take a breath. At my age, I take two."},
    "sachiko": {"ja": "踏ん張れ。隣の仲間を見ろ。この壁は私たちが守る。さあ、前へ！",
                "en": "I've seen what comes over that wall. Hold the line. With me now. We are the Wall."},
}

# Small formant-preserving pitch offsets correct the register of the designed voices.
PITCH = {"yosai": {"en": .90}}


def voice_filter(pitch):
    return f"rubberband=pitch={pitch}:formant=preserved:pitchq=quality,alimiter=limit=0.88:level=disabled"


def say_en(text):
    for k, v in SAY_EN.items():
        text = text.replace(k, v)
    return text

JA_COMMON = {
    "attack": ["はっ！", "せいっ！", "やあっ！", "とうっ！"],
    "heavy": ["でやああっ！", "うおおおっ！"],
    "hurt": ["ぐっ！", "うあっ！", "がはっ！"],
    "ko": ["ぐあああああっ……！", "そん……な……"],
    "intro": ["参る！", "いざ、尋常に勝負！"],
    "rage": ["許さん……許さんぞ！"],
    "special0": ["喰らえ！"], "special1": ["これでどうだ！"], "special2": ["見切った！"], "special3": ["受けてみよ！"],
}
EN_COMMON = {
    "attack": ["Hah!", "Hyah!", "Yah!", "Tah!"],
    "heavy": ["Raaah!", "Take this!"],
    "hurt": ["Ugh!", "Agh!", "Guh!"],
    "ko": ["Noooo...!", "Impossible..."],
    "intro": ["Let's begin!", "Face me!"],
    "rage": ["Now you've made me angry!"],
}
JA_SUPER = {
    "natsuko": "奥義、霊幕双旋！", "rensei": "無念無想の一太刀！", "gendo": "奥義、川の勝利！", "shizue": "アコドの最後の教え！",
    "haruki": "虚空の雷！", "mitsue": "影に魂なし！", "tamotsu": "麒麟の歌！", "sayo": "岩に砕けろ！",
    "yosai": "火竜の息吹！", "sachiko": "山は崩れない！", "yasurugi": "一撃。", "shogen": "戦場を読め！",
    "akuro": "業の一撃！", "chihaya": "噂より速く！", "katsuo": "白き烏賊の潮！",
}
JA_WIN = {
    "natsuko": ["壁は崩れぬ。私もな。"], "rensei": ["一太刀。残りの九百は稽古で振った。"],
    "gendo": ["証拠は決定的だった。剣もな。"], "shizue": ["三手先を読んでいた。そなたはまだ一手目だ。"],
    "haruki": ["火、風、土、水……そしてもう一つ、運だ。"], "mitsue": ["どの顔に負けたのかしら？選んでいいわよ。"],
    "tamotsu": ["公正な取引だ。そなたの誇りと、私の教訓をな。"], "sayo": ["これを噛んで。不味いでしょ？効いてる証拠よ。"],
    "yosai": ["上出来だ。俺が死んだら、もっと背が高かったと伝えてくれ。"], "sachiko": ["はっはっは！今の効いたか？壁も震えたぞ！"],
    "yasurugi": ["……ふう。"], "shogen": ["トトゥリは覚えている。そなたも忘れるな。"],
    "akuro": ["歴史は墨だ。俺はそれを書く手だ。"], "chihaya": ["遅い遅い！お守りも偽物なのに、それでも外すなんてね！"],
    "katsuo": ["私が渡すお守りは全て嘘。傷だけが正直だ。"],
}
REF_TEXT = {"ja": "我が名は{jn}！この刃、受けてみよ！手加減はせぬぞ、行くぞおっ！",
            "en": "I am {en}! Face my blade if you dare! I will not hold back, here I come!"}
JA_NAME = {"natsuko": "ヒルマ・ナツコ", "rensei": "カキタ・レンセイ", "gendo": "キツキ・ゲンドウ", "shizue": "アコド・シズエ",
           "haruki": "イサワ・ハルキ", "mitsue": "ショウスロ・ミツエ", "tamotsu": "イデ・タモツ", "sayo": "サヨ",
           "yosai": "トガシ・ヨウサイ", "sachiko": "ヒダ・サチコ", "yasurugi": "カキタ・ヤスルギ", "shogen": "アコド・ショウゲン",
           "akuro": "トガシ・アクロ", "chihaya": "チハヤ", "katsuo": "カツオ"}


def roster():
    return {r["id"]: r for r in json.loads((ROOT / "tools" / "_cache" / "roster.json").read_text(encoding="utf-8"))}


def lines_for(cid, lang, r):
    if cid == "yasurugi":                 # the silent blade: breaths, a few quiet words
        return ({"attack": ["ふっ。", "はっ。"], "heavy": ["……せいっ。"], "hurt": ["くっ。"], "ko": ["……無念。"],
                 "intro": ["……参る。"], "super": ["一撃。"], "win": ["……ふう。"]} if lang == "ja" else
                {"attack": ["Hm.", "Hah."], "heavy": ["...Hah."], "hurt": ["Kh."], "ko": ["...So be it."],
                 "intro": ["...Begin."], "super": ["One strike."], "win": ["..."]})
    if lang == "ja":
        out = {k: list(v) for k, v in JA_COMMON.items()}
        out["super"] = [JA_SUPER[cid]]
        out["win"] = JA_WIN[cid]
    else:
        out = {k: list(v) for k, v in EN_COMMON.items()}
        for i, sp in enumerate(r["specials"][:4]):
            out[f"special{i}"] = [sp["name"].split(" (")[0] + "!"]
        out["super"] = [r["super"]["name"].replace(" — ", "! ") + "!"]
        out["win"] = [q for q in r.get("quotes", [])[:2] if q.strip(".") and not q.startswith("(")]
    out.update(SIGNATURE.get(cid, {}).get(lang, {}))
    return out


def save_ogg(wav, sr, path, pitch=1):
    import soundfile as sf
    wav = np.asarray(wav, np.float32)
    peak = float(np.max(np.abs(wav))) or 1.0
    wav = wav / peak * 0.9
    tmp = str(path)[:-4] + ".wav"
    sf.write(tmp, wav, sr)
    filt = ["-af", voice_filter(pitch)] if pitch != 1 else []
    subprocess.run([FFMPEG, "-y", "-loglevel", "error", "-i", tmp, *filt, "-c:a", "libvorbis", "-q:a", "6", str(path)], check=True)
    os.remove(tmp)


def load(name):
    import torch
    from huggingface_hub import snapshot_download
    from huggingface_hub.errors import LocalEntryNotFoundError
    from qwen_tts import Qwen3TTSModel
    model_id = f"Qwen/{name}"
    try:
        model_path = snapshot_download(model_id, local_files_only=True)
    except LocalEntryNotFoundError:
        model_path = model_id
    return Qwen3TTSModel.from_pretrained(model_path, device_map="cuda:0", dtype=torch.bfloat16)


def free(m):
    import gc
    import torch
    del m
    gc.collect(); torch.cuda.empty_cache()


def design(ids, languages=("ja", "en")):
    import soundfile as sf
    m = load("Qwen3-TTS-12Hz-1.7B-VoiceDesign")
    R = roster()
    for cid in ids:
        for lang in languages:
            if (REF / lang / f"{cid}_ref.wav").exists() and "--redo" not in sys.argv:
                continue
            text = SIGNATURE_REFERENCE.get(cid, {}).get(lang) or REF_TEXT[lang].format(jn=JA_NAME[cid], en=R[cid]["name"])
            if lang == "en":
                text = say_en(text)
            delivery = "" if cid in SIGNATURE_REFERENCE else (HYPE_QUIET if cid == "yasurugi" else HYPE)
            wavs, sr = m.generate_voice_design(text=text, language="Japanese" if lang == "ja" else "English",
                                               instruct=delivery + DESC[cid])
            p = REF / lang / f"{cid}_ref.wav"; p.parent.mkdir(parents=True, exist_ok=True)
            sf.write(p, wavs[0], sr)
            (REF / lang / f"{cid}_ref.txt").write_text(text, encoding="utf-8")
            print("designed", lang, cid, flush=True)
    free(m)


def lines(ids, languages=("ja", "en")):
    m = load("Qwen3-TTS-12Hz-1.7B-Base")
    R = roster()
    for cid in ids:
        for lang in languages:
            if (OUT / lang / cid / "voice.json").exists() and "--redo" not in sys.argv:
                continue
            ref = REF / lang / f"{cid}_ref.wav"
            if not ref.exists():
                print("no reference voice for", lang, cid); continue
            prompt = m.create_voice_clone_prompt(ref_audio=str(ref), ref_text=(REF / lang / f"{cid}_ref.txt").read_text(encoding="utf-8"))
            out = OUT / lang / cid; out.mkdir(parents=True, exist_ok=True)
            meta = {}
            for line, texts in lines_for(cid, lang, R[cid]).items():
                texts = [t for t in texts if t.strip(". …")] or texts
                if not texts or not "".join(texts).strip(". …"):
                    continue
                if lang == "en":
                    texts = [say_en(t) for t in texts]
                wavs, sr = m.generate_voice_clone(text=texts, language=["Japanese" if lang == "ja" else "English"] * len(texts),
                                                  voice_clone_prompt=prompt * len(texts) if isinstance(prompt, list) else prompt)
                for k, w in enumerate(wavs):
                    save_ogg(w, sr, out / f"{line}_{k}.ogg", PITCH.get(cid, {}).get(lang, 1))
                meta[line] = len(wavs)
            (out / "voice.json").write_text(json.dumps(meta, indent=1))
            print("voiced", lang, cid, sum(meta.values()), "clips", flush=True)
    free(m)


if __name__ == "__main__":
    sys.path.insert(0, str(ROOT.parent / "tools"))
    import gen_music as gm      # only for find_ffmpeg (read-only)
    FFMPEG = gm.find_ffmpeg()
    cmd = sys.argv[1] if len(sys.argv) > 1 else "all"
    ids = [a for a in sys.argv[2:] if not a.startswith("--")] or list(DESC)
    if cmd in ("design", "all"):
        design(ids)
    if cmd in ("lines", "all"):
        lines(ids)
