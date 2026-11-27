import { IdleAnimation, SkinViewer } from "skinview3d";
import * as three from "three";
import {
  attachArmor,
  type ArmorPieces
} from "../../../apps/app/src/renderer/src/components/Minecraft/armor";

const MODEL_WIDTH = 180;
const MODEL_HEIGHT = 300;

interface PlayerModelState {
  skin: string;
  armor: string;
  dx: number;
  dy: number;
}

const clamp = (value: number, min: number, max: number) =>
  Math.min(max, Math.max(min, value));

let viewer: SkinViewer | null = null;
let currentSkin = "";
let currentArmor = "";
let detachArmor: (() => void) | null = null;

const applyLook = (dx: number, dy: number) => {
  if (!viewer) return;
  viewer.playerObject.rotation.y = clamp(dx * 1.2, -0.5, 0.5);
  viewer.playerObject.skin.head.rotation.y = clamp(dx * 2, -0.6, 0.6);
  viewer.playerObject.skin.head.rotation.x = clamp(dy * 2, -0.6, 0.6);
};

const applyArmor = (armor: string) => {
  if (!viewer || armor === currentArmor) return;
  currentArmor = armor;
  detachArmor?.();
  detachArmor = attachArmor(
    three,
    viewer.playerObject.skin,
    JSON.parse(armor || "{}") as ArmorPieces
  );
};

const update = (state: PlayerModelState) => {
  const canvas = document.getElementById("player-model") as HTMLCanvasElement;
  if (state.skin !== currentSkin) {
    currentSkin = state.skin;
    detachArmor?.();
    detachArmor = null;
    currentArmor = "";
    viewer?.dispose();
    viewer = new SkinViewer({
      canvas,
      width: MODEL_WIDTH,
      height: MODEL_HEIGHT,
      skin: state.skin,
      enableControls: false,
      zoom: 0.85
    });
    viewer.animation = new IdleAnimation();
  }
  applyArmor(state.armor);
  applyLook(state.dx, state.dy);
};

(window as unknown as { __mzPlayerModel: { update: typeof update } }).__mzPlayerModel = {
  update
};
