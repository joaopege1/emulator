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
        let fila_da_placa = Arc::clone(&fila);
        let volume_da_placa = Arc::clone(&volume);
        let mut ultima = 0.0f32;

        let stream = dispositivo.build_output_stream(
            config,
            move |saida: &mut [f32], _: &cpal::OutputCallbackInfo| {
                let mut fila = fila_da_placa.lock().unwrap();
                // Volume ao quadrado: o ouvido percebe volume em escala
                // logarítmica, e assim os passos do meio soam mais iguais.
                let v = f32::from_bits(volume_da_placa.load(Ordering::Relaxed));
                let ganho = v * v;
                for quadro in saida.chunks_mut(canais) {
                    // Se a fila secar, repete a última amostra: um estalo a menos.
                    ultima = fila.pop_front().unwrap_or(ultima);
                    quadro.fill(ultima * ganho); // o mesmo som nos dois ouvidos
                }
            },
            |erro| eprintln!("áudio: {erro}"),
            None,
        )?;
        stream.play()?;
        Ok(Self { _stream: stream, fila, volume, taxa })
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
}
