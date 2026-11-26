use {super::*, crate::index::AddressSnapshot};

#[derive(Deserialize)]
pub(in crate::subcommand::server) struct AddressPage {
  address: Address<NetworkUnchecked>,
  #[serde(default)]
  page: usize,
}

fn page_start(page: usize) -> ServerResult<usize> {
  page
    .checked_mul(PAGE_SIZE)
    .ok_or_else(|| ServerError::BadRequest("page offset out of range".into()))
}

fn checked_address(index: &Index, address: Address<NetworkUnchecked>) -> ServerResult<Address> {
  let address = address
    .require_network(index.chain().network())
    .map_err(|err| ServerError::BadRequest(err.to_string()))?;

  if !index.has_address_index() {
    return Err(ServerError::NotFound(
      "this server has no address index".into(),
    ));
  }
  Ok(address)
}

fn respond<T: Serialize>(
  index: &Index,
  address: &Address,
  read: impl FnOnce(&AddressSnapshot<'_>) -> ServerResult<T>,
) -> ServerResult {
  task::block_in_place(|| {
    let headers = [(header::CACHE_CONTROL, "no-store")];
    let Some(snapshot) = index.address_snapshot(address)? else {
      return Ok(
        (
          StatusCode::SERVICE_UNAVAILABLE,
          headers,
          "no block indexed yet",
        )
          .into_response(),
      );
    };

    Ok((headers, Json(read(&snapshot)?)).into_response())
  })
}

pub(in crate::subcommand::server) async fn inscriptions(
  Extension(index): Extension<Arc<Index>>,
  Path(AddressPage { address, page }): Path<AddressPage>,
) -> ServerResult {
  let address = checked_address(&index, address)?;
  let start = page_start(page)?;
  if !index.has_inscription_index() {
    return Err(ServerError::NotFound(
      "this server has no inscriptions index".into(),
    ));
  }
  respond(&index, &address, |snapshot| {
    let (ids, more) = snapshot.inscriptions(start, PAGE_SIZE)?;
    Ok(api::AddressInscriptions {
      indexed_height: snapshot.height,
      indexed_block_hash: snapshot.hash,
      ids,
      more,
      page,
    })
  })
}

pub(in crate::subcommand::server) async fn utxos(
  Extension(index): Extension<Arc<Index>>,
  Path(AddressPage { address, page }): Path<AddressPage>,
) -> ServerResult {
  let address = checked_address(&index, address)?;
  let start = page_start(page)?;
  respond(&index, &address, |snapshot| {
    let (utxos, more) = snapshot.utxos(start, PAGE_SIZE)?;
    Ok(api::AddressUtxos {
      indexed_height: snapshot.height,
      indexed_block_hash: snapshot.hash,
      utxos,
      more,
      page,
    })
  })
}

pub(in crate::subcommand::server) async fn value(
  Extension(index): Extension<Arc<Index>>,
  Path(address): Path<Address<NetworkUnchecked>>,
) -> ServerResult {
  let address = checked_address(&index, address)?;
  respond(&index, &address, |snapshot| {
    Ok(api::AddressValue {
      indexed_height: snapshot.height,
      indexed_block_hash: snapshot.hash,
      value: snapshot.value()?,
    })
  })
}
