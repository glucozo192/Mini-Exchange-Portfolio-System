use async_trait::async_trait;
use exchange_common::{Order, OrderSide, OrderStatus, Portfolio};
use rust_decimal::Decimal;
use sqlx::{PgPool, Postgres, Transaction};
use std::collections::HashMap;
use thiserror::Error;
use uuid::Uuid;

use crate::models::rows::{AssetRow, OrderRow, UserRow};

#[derive(Debug, Error)]
pub enum PortfolioRepositoryError {
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}

#[derive(Debug, Error)]
pub enum OrderExecutionError {
    #[error("unknown user")]
    UserNotFound,
    #[error("insufficient cash balance")]
    InsufficientCash,
    #[error("insufficient asset balance")]
    InsufficientAsset,
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}

#[async_trait]
pub trait PortfolioRepositoryTrait: Send + Sync {
    async fn get_portfolio(
        &self,
        user_id: Uuid,
    ) -> Result<Option<Portfolio>, PortfolioRepositoryError>;
    async fn get_order(&self, order_id: Uuid) -> Result<Option<Order>, PortfolioRepositoryError>;
    async fn execute_order(
        &self,
        order: &Order,
        user_id: Uuid,
        price: Decimal,
    ) -> Result<(), OrderExecutionError>;
    async fn persist_rejected_order(&self, order: &Order) -> Result<(), PortfolioRepositoryError>;
}

#[derive(Clone)]
pub struct PgPortfolioRepository {
    db: PgPool,
}

impl PgPortfolioRepository {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }

    async fn execute_buy(
        tx: &mut Transaction<'_, Postgres>,
        user_id: Uuid,
        symbol: &str,
        quantity: Decimal,
        price: Decimal,
        order_id: Uuid,
    ) -> Result<(), OrderExecutionError> {
        let user = sqlx::query_as::<_, (Uuid, Decimal)>(
            "SELECT id, cash_balance FROM users WHERE id = $1 FOR UPDATE",
        )
        .bind(user_id)
        .fetch_optional(&mut **tx)
        .await?;

        let Some((_id, cash_balance)) = user else {
            return Err(OrderExecutionError::UserNotFound);
        };

        let total_cost = price * quantity;
        if cash_balance < total_cost {
            return Err(OrderExecutionError::InsufficientCash);
        }

        sqlx::query("UPDATE users SET cash_balance = cash_balance - $1 WHERE id = $2")
            .bind(total_cost)
            .bind(user_id)
            .execute(&mut **tx)
            .await?;

        sqlx::query(
            r#"
            INSERT INTO assets (user_id, symbol, quantity)
            VALUES ($1, $2, $3)
            ON CONFLICT (user_id, symbol)
            DO UPDATE SET quantity = assets.quantity + EXCLUDED.quantity
            "#,
        )
        .bind(user_id)
        .bind(symbol)
        .bind(quantity)
        .execute(&mut **tx)
        .await?;

        Self::insert_filled_order(tx, order_id, user_id, symbol, "BUY", quantity, price).await
    }

    async fn execute_sell(
        tx: &mut Transaction<'_, Postgres>,
        user_id: Uuid,
        symbol: &str,
        quantity: Decimal,
        price: Decimal,
        order_id: Uuid,
    ) -> Result<(), OrderExecutionError> {
        let user = sqlx::query_as::<_, (Uuid,)>("SELECT id FROM users WHERE id = $1 FOR UPDATE")
            .bind(user_id)
            .fetch_optional(&mut **tx)
            .await?;

        if user.is_none() {
            return Err(OrderExecutionError::UserNotFound);
        }

        let asset = sqlx::query_as::<_, (Uuid, Decimal)>(
            "SELECT id, quantity FROM assets WHERE user_id = $1 AND symbol = $2 FOR UPDATE",
        )
        .bind(user_id)
        .bind(symbol)
        .fetch_optional(&mut **tx)
        .await?;

        let Some((asset_id, asset_quantity)) = asset else {
            return Err(OrderExecutionError::InsufficientAsset);
        };

        if asset_quantity < quantity {
            return Err(OrderExecutionError::InsufficientAsset);
        }

        let proceeds = price * quantity;

        sqlx::query("UPDATE assets SET quantity = quantity - $1 WHERE id = $2")
            .bind(quantity)
            .bind(asset_id)
            .execute(&mut **tx)
            .await?;

        sqlx::query("UPDATE users SET cash_balance = cash_balance + $1 WHERE id = $2")
            .bind(proceeds)
            .bind(user_id)
            .execute(&mut **tx)
            .await?;

        Self::insert_filled_order(tx, order_id, user_id, symbol, "SELL", quantity, price).await
    }

    async fn insert_filled_order(
        tx: &mut Transaction<'_, Postgres>,
        order_id: Uuid,
        user_id: Uuid,
        symbol: &str,
        side: &str,
        quantity: Decimal,
        price: Decimal,
    ) -> Result<(), OrderExecutionError> {
        sqlx::query(
            r#"
            INSERT INTO orders (id, user_id, symbol, side, quantity, price, status)
            VALUES ($1, $2, $3, $4, $5, $6, 'FILLED')
            "#,
        )
        .bind(order_id)
        .bind(user_id)
        .bind(symbol)
        .bind(side)
        .bind(quantity)
        .bind(price)
        .execute(&mut **tx)
        .await?;

        Ok(())
    }
}

#[async_trait]
impl PortfolioRepositoryTrait for PgPortfolioRepository {
    async fn get_portfolio(
        &self,
        user_id: Uuid,
    ) -> Result<Option<Portfolio>, PortfolioRepositoryError> {
        let user = sqlx::query_as::<_, UserRow>("SELECT id, cash_balance FROM users WHERE id = $1")
            .bind(user_id)
            .fetch_optional(&self.db)
            .await?;

        let Some(user) = user else {
            return Ok(None);
        };

        let asset_rows = sqlx::query_as::<_, AssetRow>(
            "SELECT id, user_id, symbol, quantity FROM assets WHERE user_id = $1 ORDER BY symbol",
        )
        .bind(user_id)
        .fetch_all(&self.db)
        .await?;

        let assets = asset_rows
            .into_iter()
            .map(|asset| (asset.symbol, asset.quantity))
            .collect::<HashMap<_, _>>();

        Ok(Some(Portfolio {
            user_id: user.id.to_string(),
            cash: user.cash_balance,
            assets,
        }))
    }

    async fn get_order(&self, order_id: Uuid) -> Result<Option<Order>, PortfolioRepositoryError> {
        let order = sqlx::query_as::<_, OrderRow>(
            "SELECT id, user_id, symbol, side, quantity, price, status, reason, created_at FROM orders WHERE id = $1",
        )
        .bind(order_id)
        .fetch_optional(&self.db)
        .await?;

        Ok(order.map(order_row_to_api))
    }

    async fn execute_order(
        &self,
        order: &Order,
        user_id: Uuid,
        price: Decimal,
    ) -> Result<(), OrderExecutionError> {
        let mut tx = self.db.begin().await?;

        let execution = match order.side {
            OrderSide::Buy => {
                Self::execute_buy(
                    &mut tx,
                    user_id,
                    &order.symbol,
                    order.quantity,
                    price,
                    order.id,
                )
                .await
            }
            OrderSide::Sell => {
                Self::execute_sell(
                    &mut tx,
                    user_id,
                    &order.symbol,
                    order.quantity,
                    price,
                    order.id,
                )
                .await
            }
        };

        match execution {
            Ok(()) => {
                tx.commit().await?;
                Ok(())
            }
            Err(err) => {
                let _ = tx.rollback().await;
                Err(err)
            }
        }
    }

    async fn persist_rejected_order(&self, order: &Order) -> Result<(), PortfolioRepositoryError> {
        let Ok(user_id) = order.user_id.parse::<Uuid>() else {
            return Ok(());
        };

        let side = match order.side {
            OrderSide::Buy => "BUY",
            OrderSide::Sell => "SELL",
        };

        sqlx::query(
            r#"
            INSERT INTO orders (id, user_id, symbol, side, quantity, price, status, reason)
            VALUES ($1, $2, $3, $4, $5, $6, 'REJECTED', $7)
            ON CONFLICT (id) DO NOTHING
            "#,
        )
        .bind(order.id)
        .bind(user_id)
        .bind(&order.symbol)
        .bind(side)
        .bind(order.quantity)
        .bind(order.price)
        .bind(&order.reason)
        .execute(&self.db)
        .await?;

        Ok(())
    }
}

fn order_row_to_api(row: OrderRow) -> Order {
    Order {
        id: row.id,
        user_id: row.user_id.to_string(),
        symbol: row.symbol,
        side: match row.side.as_str() {
            "SELL" => OrderSide::Sell,
            _ => OrderSide::Buy,
        },
        quantity: row.quantity,
        price: row.price,
        status: match row.status.as_str() {
            "FILLED" => OrderStatus::Executed,
            _ => OrderStatus::Rejected,
        },
        reason: row.reason,
        created_at: row.created_at,
    }
}
