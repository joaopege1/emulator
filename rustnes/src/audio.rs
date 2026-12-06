//! A saída de som. O cpal chama uma função nossa numa thread própria sempre
//! que a placa de som precisa de mais amostras; o emulador, na thread
//! principal, vai deixando amostras numa fila que as duas threads compartilham.
//!
//! `Arc<Mutex<...>>`: `Arc` deixa as duas threads serem donas da fila ao mesmo
//! tempo; `Mutex` garante que só uma mexe nela de cada vez. Sem isso, o Rust
//! nem compila: é o compilador impedindo uma condição de corrida.

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use std::collections::VecDeque;
use std::error::Error;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

pub struct Som {
    // Guardado só para o som continuar tocando: soltar o stream o desliga.
    _stream: cpal::Stream,
    fila: Arc<Mutex<VecDeque<f32>>>,
    /// Os efeitos do emulador (o som de conquista), tocados por cima do jogo.
    /// Fila separada: tocam até com o jogo pausado, quando a outra seca.
    efeitos: Arc<Mutex<VecDeque<f32>>>,
    /// O volume (0.0 a 1.0) guardado como os bits de um f32. Um atômico deixa
    /// a thread principal mudar e a do áudio ler sem nenhuma das duas esperar.
    volume: Arc<AtomicU32>,
    /// Amostras por segundo que a placa de som pede.
    pub taxa: u32,
}

impl Som {
    pub fn mudar_volume(&self, volume: f32) {
        self.volume.store(volume.clamp(0.0, 1.0).to_bits(), Ordering::Relaxed);
    }

    pub fn abrir(volume_inicial: f32) -> Result<Self, Box<dyn Error>> {
        let host = cpal::default_host();
        let dispositivo = host.default_output_device().ok_or("nenhuma saída de áudio")?;
        let padrao = dispositivo.default_output_config()?;
        if padrao.sample_format() != cpal::SampleFormat::F32 {
            return Err(format!("formato de áudio não suportado: {}", padrao.sample_format()).into());
        }
        let config: cpal::StreamConfig = padrao.into();
        let taxa = config.sample_rate;
        let canais = config.channels as usize;

        let fila = Arc::new(Mutex::new(VecDeque::with_capacity(taxa as usize)));
        let volume = Arc::new(AtomicU32::new(volume_inicial.clamp(0.0, 1.0).to_bits()));
        let efeitos = Arc::new(Mutex::new(VecDeque::new()));
        let fila_da_placa = Arc::clone(&fila);
        let efeitos_da_placa = Arc::clone(&efeitos);
        let volume_da_placa = Arc::clone(&volume);
        let mut ultima = 0.0f32;

        let stream = dispositivo.build_output_stream(
            config,
            move |saida: &mut [f32], _: &cpal::OutputCallbackInfo| {
                let mut fila = fila_da_placa.lock().unwrap();
                let mut efeitos = efeitos_da_placa.lock().unwrap();
                // Volume ao quadrado: o ouvido percebe volume em escala
                // logarítmica, e assim os passos do meio soam mais iguais.
                let v = f32::from_bits(volume_da_placa.load(Ordering::Relaxed));
                let ganho = v * v;
                for quadro in saida.chunks_mut(canais) {
                    // Se a fila secar, repete a última amostra: um estalo a menos.
                    ultima = fila.pop_front().unwrap_or(ultima);
                    let efeito = efeitos.pop_front().unwrap_or(0.0);
                    quadro.fill((ultima + efeito) * ganho); // o mesmo som nos dois ouvidos
                }
            },
            |erro| eprintln!("áudio: {erro}"),
            None,
        )?;
        stream.play()?;
        Ok(Self { _stream: stream, fila, efeitos, volume, taxa })
    }

    pub fn enviar(&self, amostras: &[f32]) {
        let mut fila = self.fila.lock().unwrap();
        fila.extend(amostras);
        // Mais de 1/5 de segundo esperando é atraso demais: descarta o mais velho.
        let limite = self.taxa as usize / 5;
        if fila.len() > limite {
            let sobra = fila.len() - limite;
            fila.drain(..sobra);
        }
    }

    pub fn na_fila(&self) -> usize {
        self.fila.lock().unwrap().len()
    }

    /// Toca um efeito por cima do jogo (interrompe o anterior, se houver).
    pub fn tocar_efeito(&self, amostras: &[f32]) {
        let mut efeitos = self.efeitos.lock().unwrap();
        efeitos.clear();
        efeitos.extend(amostras);
    }
}

/// O som de conquista: um arpejo subindo (sol, dó, mi, sol) que termina num
/// dó agudo soando, numa onda de pulso de 25% como a do NES. Uns 0,85 s.
pub fn som_de_conquista(taxa: u32) -> Vec<f32> {
    let taxa = taxa as f32;
    // (frequência em Hz, começa em s, dura s, some em s)
    const NOTAS: [(f32, f32, f32, f32); 5] = [
        (783.99, 0.00, 0.20, 0.10),
        (1046.50, 0.07, 0.20, 0.10),
        (1318.51, 0.14, 0.20, 0.10),
        (1567.98, 0.21, 0.25, 0.12),
        (2093.00, 0.28, 0.57, 0.22),
    ];
    let mut som = vec![0.0f32; (0.85 * taxa) as usize];
    for (frequencia, comeca, dura, some) in NOTAS {
        let inicio = (comeca * taxa) as usize;
        for k in 0..(dura * taxa) as usize {
            let Some(amostra) = som.get_mut(inicio + k) else { break };
            let t = k as f32 / taxa;
            // Pulso de 25%, sem nível DC: 3/4 abaixo de zero, 1/4 acima.
            let onda = if (t * frequencia).fract() < 0.25 { 0.75 } else { -0.25 };
            // Entra em 4 ms e sai nos últimos 10 ms: sem estalos.
            let entrada = (t / 0.004).min(1.0);
            let saida = ((dura - t) / 0.010).clamp(0.0, 1.0);
            *amostra += onda * entrada * saida * (-t / some).exp() * 0.35;
        }
    }
    // Um passa-baixa leve tira o chiado das quinas da onda.
    let alfa = 1.0 - (-2.0 * std::f32::consts::PI * 6000.0 / taxa).exp();
    let mut filtrado = 0.0;
    for amostra in &mut som {
        filtrado += alfa * (*amostra - filtrado);
        *amostra = filtrado;
    }
    som
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn som_de_conquista_soa_sem_estalar() {
        let taxa = 48_000;
        let som = som_de_conquista(taxa);
        assert_eq!(som.len(), 40_800, "0,85 s");
        let pico = som.iter().fold(0.0f32, |m, a| m.max(a.abs()));
        assert!((0.15..0.8).contains(&pico), "audível sem estourar: {pico}");
        assert!(som[0].abs() < 0.01, "começa do silêncio");
        let fim = &som[som.len() - 240..]; // os últimos 5 ms
        assert!(fim.iter().all(|a| a.abs() < 0.01), "termina no silêncio");
        let media = som.iter().sum::<f32>() / som.len() as f32;
        assert!(media.abs() < 0.01, "sem nível DC: {media}");
    }
}
