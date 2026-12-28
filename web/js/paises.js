// RAGIS · los países de América Latina y el Caribe por los que se puede filtrar, y su nombre en el idioma de la pantalla.
import { IDIOMA } from './base.js';

const CODIGOS = 'AR BO BR BZ CL CO CR CU DO EC GT GY HN HT JM MX NI PA PE PR PY SR SV TT UY VE'.split(' ');
const nombres = new Intl.DisplayNames([IDIOMA], { type: 'region' });
export const nombreDePais = (k) => nombres.of(k) || k;
export const REGION = [...CODIGOS].sort((a, b) => nombreDePais(a).localeCompare(nombreDePais(b), IDIOMA));
