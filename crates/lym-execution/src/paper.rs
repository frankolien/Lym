use crate::{Broker, FillModel};
use async_trait::async_trait;
use lym_core::{Fill, LymError, Order, Result, Symbol};
use std::collections::HashMap;
use std::sync::Mutex;

/// A broker that simulates execution by filling against the last price it was
/// told about, through a [`FillModel`]. Suitable for live *paper* trading and
/// for integration-testing the engine without touching a real venue.
pub struct PaperBroker {
    model: FillModel,
    last_price: Mutex<HashMap<Symbol, f64>>,
}

impl PaperBroker {
    pub fn new(model: FillModel) -> Self {
        PaperBroker {
            model,
            last_price: Mutex::new(HashMap::new()),
        }
    }
}

#[async_trait]
impl Broker for PaperBroker {
    fn name(&self) -> &str {
        "paper"
    }

    async fn on_price(&self, symbol: &Symbol, price: f64) {
        self.last_price
            .lock()
            .unwrap()
            .insert(symbol.clone(), price);
    }

    async fn submit(&self, order: Order) -> Result<Fill> {
        let ref_price = {
            let prices = self.last_price.lock().unwrap();
            prices.get(&order.symbol).copied()
        };
        match ref_price {
            Some(px) => Ok(self.model.fill(&order, px)),
            None => Err(LymError::Execution(format!(
                "no price seen for {} yet",
                order.symbol
            ))),
        }
    }
}
